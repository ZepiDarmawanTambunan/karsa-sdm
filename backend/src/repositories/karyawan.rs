use crate::entities::karyawan;
use crate::models::KaryawanInput;
use sea_orm::*;

#[derive(Clone)]
pub struct KaryawanRepository { db: DatabaseConnection }
impl KaryawanRepository {
    pub fn new(db: DatabaseConnection) -> Self { Self { db } }
    pub async fn list(&self, search: Option<&str>, divisi: Option<&str>, status: Option<&str>) -> Result<Vec<karyawan::Model>, DbErr> {
        self.list_cabang(search, divisi, status, None).await
    }
    /// Seperti list() + filter cabang (migrasi 018). Filter cabang
    /// hanya menyaring tampilan — bukan isolasi data.
    pub async fn list_cabang(&self, search: Option<&str>, divisi: Option<&str>, status: Option<&str>, cabang_id: Option<i32>) -> Result<Vec<karyawan::Model>, DbErr> {
        let mut q = karyawan::Entity::find();
        if let Some(s) = search { if !s.is_empty() { q = q.filter(karyawan::Column::Nama.like(format!("%{s}%"))); } }
        if let Some(d) = divisi { if !d.is_empty() { q = q.filter(karyawan::Column::Divisi.eq(d)); } }
        if let Some(s) = status { if !s.is_empty() { q = q.filter(karyawan::Column::Status.eq(s)); } }
        if let Some(c) = cabang_id { q = q.filter(karyawan::Column::CabangId.eq(c)); }
        q.order_by_asc(karyawan::Column::Id).all(&self.db).await
    }
    /// Tetapkan cabang (dipakai seed contoh migrasi 018).
    pub async fn set_cabang(&self, id: i32, cabang_id: Option<i32>) -> Result<(), DbErr> {
        let Some(m) = self.find_by_id(id).await? else { return Ok(()) };
        let mut a: karyawan::ActiveModel = m.into();
        a.cabang_id = Set(cabang_id);
        a.update(&self.db).await?;
        Ok(())
    }
    pub async fn find_by_id(&self, id: i32) -> Result<Option<karyawan::Model>, DbErr> {
        karyawan::Entity::find_by_id(id).one(&self.db).await
    }
    /// Cari berdasarkan email persis (untuk cek keunikan → 409 CONFLICT).
    pub async fn find_by_email(&self, email: &str) -> Result<Option<karyawan::Model>, DbErr> {
        karyawan::Entity::find().filter(karyawan::Column::Email.eq(email)).one(&self.db).await
    }
    pub async fn list_aktif(&self) -> Result<Vec<karyawan::Model>, DbErr> {
        karyawan::Entity::find().filter(karyawan::Column::Status.eq("Aktif")).order_by_asc(karyawan::Column::Id).all(&self.db).await
    }
    pub async fn count_all(&self) -> Result<u64, DbErr> { karyawan::Entity::find().count(&self.db).await }
    pub async fn count_by_status(&self, status: &str) -> Result<u64, DbErr> {
        karyawan::Entity::find().filter(karyawan::Column::Status.eq(status)).count(&self.db).await
    }
    /// Total "karyawan aktif" untuk dashboard: semua karyawan KECUALI yang
    /// berstatus Nonaktif (karyawan Cuti tetap terhitung — ia masih karyawan
    /// aktif yang sedang mengambil cuti).
    pub async fn count_selain_nonaktif(&self) -> Result<u64, DbErr> {
        karyawan::Entity::find().filter(karyawan::Column::Status.ne("Nonaktif")).count(&self.db).await
    }
    /// Daftar divisi DINAMIS: nilai distinct dari kolom divisi tabel
    /// karyawan, terurut abjad. Divisi baru yang lahir dari data karyawan
    /// otomatis muncul di sini — tidak ada daftar divisi di kode.
    pub async fn list_divisi(&self) -> Result<Vec<String>, DbErr> {
        let rows = karyawan::Entity::find()
            .order_by_asc(karyawan::Column::Divisi).all(&self.db).await?;
        let mut out: Vec<String> = Vec::new();
        for r in rows { if !r.divisi.is_empty() && !out.contains(&r.divisi) { out.push(r.divisi); } }
        Ok(out)
    }
    pub async fn create(&self, i: &KaryawanInput) -> Result<karyawan::Model, DbErr> {
        karyawan::ActiveModel {
            nama: Set(i.nama.clone()), email: Set(i.email.clone()), telepon: Set(i.telepon.clone().unwrap_or_default()),
            divisi: Set(i.divisi.clone()), jabatan: Set(i.jabatan.clone()),
            status: Set(i.status.clone().unwrap_or_else(|| "Aktif".to_string())),
            tanggal_masuk: Set(i.tanggal_masuk.clone()), gaji_pokok: Set(i.gaji_pokok),
            status_ptkp: Set(i.status_ptkp.clone().unwrap_or_else(|| "TK/0".to_string())),
            npwp: Set(i.npwp.clone()), kelas_risiko_jkk: Set(i.kelas_risiko_jkk),
            ikut_bpjs_kes: Set(i.ikut_bpjs_kes.unwrap_or(true)),
            ikut_bpjs_tk: Set(i.ikut_bpjs_tk.unwrap_or(true)),
            nama_bank: Set(i.nama_bank.clone()), rekening_bank: Set(i.rekening_bank.clone()),
            atasan_id: Set(i.atasan_id),
            jenis_kelamin: Set(i.jenis_kelamin.clone()),
            provinsi: Set(i.provinsi.clone()), kabupaten_kota: Set(i.kabupaten_kota.clone()),
            cabang_id: Set(i.cabang_id),
            ..Default::default()
        }.insert(&self.db).await
    }
    pub async fn update(&self, id: i32, i: &KaryawanInput) -> Result<Option<karyawan::Model>, DbErr> {
        let Some(m) = self.find_by_id(id).await? else { return Ok(None) };
        let mut a: karyawan::ActiveModel = m.into();
        a.nama = Set(i.nama.clone()); a.email = Set(i.email.clone());
        a.telepon = Set(i.telepon.clone().unwrap_or_default());
        a.divisi = Set(i.divisi.clone()); a.jabatan = Set(i.jabatan.clone());
        if let Some(s) = &i.status { a.status = Set(s.clone()); }
        a.tanggal_masuk = Set(i.tanggal_masuk.clone()); a.gaji_pokok = Set(i.gaji_pokok);
        // Kolom baru: PUT mengganti nilai (null = kosongkan), kecuali
        // status_ptkp yang kosong berarti kembali ke bawaan TK/0.
        a.status_ptkp = Set(i.status_ptkp.clone().unwrap_or_else(|| "TK/0".to_string()));
        a.npwp = Set(i.npwp.clone()); a.kelas_risiko_jkk = Set(i.kelas_risiko_jkk);
        a.ikut_bpjs_kes = Set(i.ikut_bpjs_kes.unwrap_or(true));
        a.ikut_bpjs_tk = Set(i.ikut_bpjs_tk.unwrap_or(true));
        a.nama_bank = Set(i.nama_bank.clone()); a.rekening_bank = Set(i.rekening_bank.clone());
        a.atasan_id = Set(i.atasan_id);
        a.jenis_kelamin = Set(i.jenis_kelamin.clone());
        a.provinsi = Set(i.provinsi.clone()); a.kabupaten_kota = Set(i.kabupaten_kota.clone());
        a.cabang_id = Set(i.cabang_id);
        Ok(Some(a.update(&self.db).await?))
    }
    /// Tetapkan atasan langsung (dipakai seed data contoh; jalur
    /// pemakaian normal adalah form karyawan).
    pub async fn set_atasan(&self, id: i32, atasan_id: Option<i32>) -> Result<(), DbErr> {
        let Some(m) = self.find_by_id(id).await? else { return Ok(()) };
        let mut a: karyawan::ActiveModel = m.into();
        a.atasan_id = Set(atasan_id);
        a.update(&self.db).await?;
        Ok(())
    }
    /// Tetapkan jenis kelamin + wilayah (dipakai seed data contoh
    /// migrasi 013; jalur normal lewat form karyawan).
    pub async fn set_gender_wilayah(&self, id: i32, jenis_kelamin: Option<&str>, provinsi: Option<&str>, kabupaten_kota: Option<&str>) -> Result<(), DbErr> {
        let Some(m) = self.find_by_id(id).await? else { return Ok(()) };
        let mut a: karyawan::ActiveModel = m.into();
        a.jenis_kelamin = Set(jenis_kelamin.map(|s| s.to_string()));
        a.provinsi = Set(provinsi.map(|s| s.to_string()));
        a.kabupaten_kota = Set(kabupaten_kota.map(|s| s.to_string()));
        a.update(&self.db).await?;
        Ok(())
    }
    /// Tetapkan status PTKP (dipakai seed data contoh).
    pub async fn set_status_ptkp(&self, id: i32, status_ptkp: &str) -> Result<(), DbErr> {
        let Some(m) = self.find_by_id(id).await? else { return Ok(()) };
        let mut a: karyawan::ActiveModel = m.into();
        a.status_ptkp = Set(status_ptkp.to_string());
        a.update(&self.db).await?;
        Ok(())
    }
    /// Ubah status karyawan (Aktif/Cuti/Nonaktif). Inilah pengganti fitur
    /// hapus: karyawan yang berelasi TIDAK dihapus — dinonaktifkan —
    /// sehingga seluruh riwayatnya (absensi, cuti, payroll, kinerja,
    /// onboarding) tetap utuh dan bisa dilihat.
    pub async fn update_status(&self, id: i32, status: &str) -> Result<Option<karyawan::Model>, DbErr> {
        let Some(m) = self.find_by_id(id).await? else { return Ok(None) };
        let mut a: karyawan::ActiveModel = m.into();
        a.status = Set(status.to_string());
        Ok(Some(a.update(&self.db).await?))
    }
}
