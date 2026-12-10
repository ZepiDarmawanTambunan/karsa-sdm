use crate::entities::absensi;
use sea_orm::*;

#[derive(Clone)]
pub struct AbsensiRepository { db: DatabaseConnection }
impl AbsensiRepository {
    pub fn new(db: DatabaseConnection) -> Self { Self { db } }
    pub async fn list(&self, tanggal: Option<&str>, karyawan_id: Option<i32>) -> Result<Vec<absensi::Model>, DbErr> {
        let mut q = absensi::Entity::find();
        if let Some(t) = tanggal { if !t.is_empty() { q = q.filter(absensi::Column::Tanggal.eq(t)); } }
        if let Some(k) = karyawan_id { q = q.filter(absensi::Column::KaryawanId.eq(k)); }
        q.order_by_asc(absensi::Column::Tanggal).order_by_asc(absensi::Column::Id).all(&self.db).await
    }
    pub async fn list_between(&self, dari: &str, sampai: &str) -> Result<Vec<absensi::Model>, DbErr> {
        absensi::Entity::find()
            .filter(absensi::Column::Tanggal.gte(dari))
            .filter(absensi::Column::Tanggal.lte(sampai))
            .order_by_asc(absensi::Column::Tanggal).all(&self.db).await
    }
    pub async fn find_by_karyawan_tanggal(&self, karyawan_id: i32, tanggal: &str) -> Result<Option<absensi::Model>, DbErr> {
        absensi::Entity::find()
            .filter(absensi::Column::KaryawanId.eq(karyawan_id))
            .filter(absensi::Column::Tanggal.eq(tanggal)).one(&self.db).await
    }
    /// Buat catatan absensi DENGAN snapshot nama/divisi karyawan saat
    /// catatan dibuat (migrasi 002) — riwayat tidak berubah walau master
    /// karyawan berpindah divisi/berganti nama sesudahnya.
    #[allow(clippy::too_many_arguments)]
    pub async fn create(&self, karyawan_id: i32, tanggal: &str, jam_masuk: Option<String>, jam_keluar: Option<String>, status: &str, lembur_jam: f64, nama_snapshot: &str, divisi_snapshot: &str) -> Result<absensi::Model, DbErr> {
        self.create_berjadwal(karyawan_id, tanggal, jam_masuk, jam_keluar, status, lembur_jam, nama_snapshot, divisi_snapshot, None, None).await
    }
    /// Buat catatan absensi lengkap dengan SNAPSHOT JADWAL (migrasi
    /// 004): nama pola/shift + jam masuk/keluar jadwal yang berlaku
    /// saat check-in, dan keterangan konteks (mis. di luar hari kerja).
    #[allow(clippy::too_many_arguments)]
    pub async fn create_berjadwal(&self, karyawan_id: i32, tanggal: &str, jam_masuk: Option<String>, jam_keluar: Option<String>, status: &str, lembur_jam: f64, nama_snapshot: &str, divisi_snapshot: &str, jadwal: Option<(&str, &str, &str)>, keterangan: Option<&str>) -> Result<absensi::Model, DbErr> {
        self.create_berjadwal_tol(karyawan_id, tanggal, jam_masuk, jam_keluar, status, lembur_jam, nama_snapshot, divisi_snapshot, jadwal, None, keterangan).await
    }
    /// Varian dengan snapshot TOLERANSI jadwal (migrasi 024): tuple
    /// jadwal tetap (nama, masuk, keluar); toleransi menit pola/shift
    /// yang berlaku disimpan terpisah agar rekap keterlambatan
    /// historis stabil walau pola diubah sesudahnya.
    #[allow(clippy::too_many_arguments)]
    pub async fn create_berjadwal_tol(&self, karyawan_id: i32, tanggal: &str, jam_masuk: Option<String>, jam_keluar: Option<String>, status: &str, lembur_jam: f64, nama_snapshot: &str, divisi_snapshot: &str, jadwal: Option<(&str, &str, &str)>, toleransi_menit: Option<i32>, keterangan: Option<&str>) -> Result<absensi::Model, DbErr> {
        let (jn, jm, jk) = match jadwal {
            Some((n, m, k)) => (Some(n.to_string()), Some(m.to_string()), Some(k.to_string())),
            None => (None, None, None),
        };
        absensi::ActiveModel {
            karyawan_id: Set(karyawan_id), tanggal: Set(tanggal.to_string()),
            jam_masuk: Set(jam_masuk), jam_keluar: Set(jam_keluar),
            status: Set(status.to_string()), lembur_jam: Set(lembur_jam),
            nama_snapshot: Set(Some(nama_snapshot.to_string())), divisi_snapshot: Set(Some(divisi_snapshot.to_string())),
            jadwal_nama_snapshot: Set(jn), jadwal_masuk_snapshot: Set(jm), jadwal_keluar_snapshot: Set(jk),
            jadwal_toleransi_snapshot: Set(toleransi_menit),
            keterangan: Set(keterangan.map(|s| s.to_string())),
            ..Default::default()
        }.insert(&self.db).await
    }
    /// Checkout: mengisi jam keluar DAN lembur (dihitung pemanggil dari
    /// snapshot jadwal baris ini). None bila baris tidak ada (tanpa
    /// panic/expect di jalur request — pemanggil memetakan None ke 404).
    pub async fn checkout(&self, id: i32, jam_keluar: &str, lembur_jam: f64) -> Result<Option<absensi::Model>, DbErr> {
        let Some(m) = absensi::Entity::find_by_id(id).one(&self.db).await? else { return Ok(None) };
        let mut a: absensi::ActiveModel = m.into();
        a.jam_keluar = Set(Some(jam_keluar.to_string()));
        a.lembur_jam = Set(lembur_jam);
        Ok(Some(a.update(&self.db).await?))
    }
    pub async fn find_by_id(&self, id: i32) -> Result<Option<absensi::Model>, DbErr> {
        absensi::Entity::find_by_id(id).one(&self.db).await
    }
    /// Isi absen MASUK pada baris yang SUDAH ada tetapi belum punya
    /// jam masuk (mis. baris "Alpa" bawaan seed atau baris kosong
    /// buatan sistem): dipakai absensi online agar satu hari tetap
    /// satu baris. Snapshot jadwal hanya ditimpa bila pemanggil
    /// memberi jadwal baru (baris lama tanpa snapshot).
    #[allow(clippy::too_many_arguments)]
    pub async fn isi_masuk(&self, id: i32, jam_masuk: &str, status: &str, jadwal: Option<(&str, &str, &str)>, keterangan: Option<&str>) -> Result<Option<absensi::Model>, DbErr> {
        self.isi_masuk_tol(id, jam_masuk, status, jadwal, None, keterangan).await
    }
    /// Seperti isi_masuk, plus snapshot toleransi jadwal (migrasi
    /// 024) yang hanya ditulis bersama snapshot jadwal baru.
    #[allow(clippy::too_many_arguments)]
    pub async fn isi_masuk_tol(&self, id: i32, jam_masuk: &str, status: &str, jadwal: Option<(&str, &str, &str)>, toleransi_menit: Option<i32>, keterangan: Option<&str>) -> Result<Option<absensi::Model>, DbErr> {
        let Some(m) = self.find_by_id(id).await? else { return Ok(None) };
        let mut a: absensi::ActiveModel = m.into();
        a.jam_masuk = Set(Some(jam_masuk.to_string()));
        a.status = Set(status.to_string());
        if let Some((n, jm, jk)) = jadwal {
            a.jadwal_nama_snapshot = Set(Some(n.to_string()));
            a.jadwal_masuk_snapshot = Set(Some(jm.to_string()));
            a.jadwal_keluar_snapshot = Set(Some(jk.to_string()));
            a.jadwal_toleransi_snapshot = Set(toleransi_menit);
        }
        if keterangan.is_some() { a.keterangan = Set(keterangan.map(|s| s.to_string())); }
        Ok(Some(a.update(&self.db).await?))
    }
    /// Simpan path foto absen masuk (migrasi 023) pada baris ini.
    pub async fn set_foto_masuk(&self, id: i32, path: &str) -> Result<Option<absensi::Model>, DbErr> {
        let Some(m) = self.find_by_id(id).await? else { return Ok(None) };
        let mut a: absensi::ActiveModel = m.into();
        a.foto_masuk = Set(Some(path.to_string()));
        Ok(Some(a.update(&self.db).await?))
    }
    /// Simpan path foto absen keluar (migrasi 023) pada baris ini.
    pub async fn set_foto_keluar(&self, id: i32, path: &str) -> Result<Option<absensi::Model>, DbErr> {
        let Some(m) = self.find_by_id(id).await? else { return Ok(None) };
        let mut a: absensi::ActiveModel = m.into();
        a.foto_keluar = Set(Some(path.to_string()));
        Ok(Some(a.update(&self.db).await?))
    }
    /// Isi snapshot lokasi check-in (migrasi 013) pada baris yang
    /// baru dibuat: koordinat perangkat (bila ada), jarak terhitung
    /// dari titik kantor, dan penandanya. Check-in tidak pernah
    /// ditolak karena lokasi — ini murni catatan.
    pub async fn set_lokasi(&self, id: i32, lat: Option<f64>, long: Option<f64>, jarak_meter: Option<f64>, penanda: Option<&str>) -> Result<Option<absensi::Model>, DbErr> {
        let Some(m) = self.find_by_id(id).await? else { return Ok(None) };
        let mut a: absensi::ActiveModel = m.into();
        a.lokasi_lat = Set(lat); a.lokasi_long = Set(long);
        a.jarak_meter = Set(jarak_meter);
        a.penanda_lokasi = Set(penanda.map(|s| s.to_string()));
        Ok(Some(a.update(&self.db).await?))
    }
    /// Daftar baris absensi "Dinas" OTOMATIS milik satu perjalanan
    /// dinas: status "Dinas" + keterangan = penanda perjalanan itu +
    /// tanpa jam masuk (baris buatan sistem). Baris absensi lain —
    /// check-in manual, seed, atau "Dinas" perjalanan lain — tidak
    /// pernah cocok dengan penanda unik per pengajuan ini.
    pub async fn list_dinas_otomatis(&self, karyawan_id: i32, penanda: &str) -> Result<Vec<absensi::Model>, DbErr> {
        absensi::Entity::find()
            .filter(absensi::Column::KaryawanId.eq(karyawan_id))
            .filter(absensi::Column::Status.eq("Dinas"))
            .filter(absensi::Column::Keterangan.eq(penanda))
            .filter(absensi::Column::JamMasuk.is_null())
            .order_by_asc(absensi::Column::Tanggal).all(&self.db).await
    }
    /// Alihkan penanda keterangan satu baris absensi ke perjalanan
    /// dinas lain (dipakai saat baris "Dinas" tetap berlaku karena
    /// dicakup perjalanan lain yang Disetujui — lihat service
    /// perjalanan). None bila baris tidak ada.
    pub async fn ubah_keterangan(&self, id: i32, penanda_baru: &str) -> Result<Option<absensi::Model>, DbErr> {
        let Some(m) = self.find_by_id(id).await? else { return Ok(None) };
        let mut a: absensi::ActiveModel = m.into();
        a.keterangan = Set(Some(penanda_baru.to_string()));
        Ok(Some(a.update(&self.db).await?))
    }
    /// Hapus SATU baris absensi berdasarkan id. Pemanggil (service
    /// perjalanan) hanya memanggil ini untuk baris "Dinas" otomatis
    /// yang sudah teridentifikasi lewat penandanya.
    pub async fn hapus_by_id(&self, id: i32) -> Result<u64, DbErr> {
        let res = absensi::Entity::delete_by_id(id).exec(&self.db).await?;
        Ok(res.rows_affected)
    }
    pub async fn count_on(&self, tanggal: &str, statuses: &[&str]) -> Result<u64, DbErr> {
        let mut cond = Condition::any();
        for s in statuses { cond = cond.add(absensi::Column::Status.eq(*s)); }
        absensi::Entity::find().filter(absensi::Column::Tanggal.eq(tanggal)).filter(cond).count(&self.db).await
    }
}
