use crate::entities::cuti;
use sea_orm::*;

#[derive(Clone)]
pub struct CutiRepository { db: DatabaseConnection }
impl CutiRepository {
    pub fn new(db: DatabaseConnection) -> Self { Self { db } }
    pub async fn list(&self, status: Option<&str>) -> Result<Vec<cuti::Model>, DbErr> {
        let mut q = cuti::Entity::find();
        if let Some(s) = status { if !s.is_empty() { q = q.filter(cuti::Column::Status.eq(s)); } }
        q.order_by_asc(cuti::Column::Id).all(&self.db).await
    }
    pub async fn find_by_id(&self, id: i32) -> Result<Option<cuti::Model>, DbErr> {
        cuti::Entity::find_by_id(id).one(&self.db).await
    }
    pub async fn count_by_status(&self, status: &str) -> Result<u64, DbErr> {
        cuti::Entity::find().filter(cuti::Column::Status.eq(status)).count(&self.db).await
    }
    /// Buat pengajuan cuti DENGAN snapshot nama/divisi karyawan saat
    /// pengajuan dibuat (migrasi 002). Status awal dihitung alur
    /// berjenjang oleh pemanggil (MENUNGGU_ATASAN / MENUNGGU_HR);
    /// jenis_cuti_id + jumlah_hari dari master & hitung hari kerja
    /// (migrasi 010).
    #[allow(clippy::too_many_arguments)]
    pub async fn create(&self, karyawan_id: i32, jenis: &str, mulai: &str, selesai: &str, alasan: &str, nama_snapshot: &str, divisi_snapshot: &str, status_awal: &str, jenis_cuti_id: Option<i32>, jumlah_hari: Option<f64>) -> Result<cuti::Model, DbErr> {
        cuti::ActiveModel {
            karyawan_id: Set(karyawan_id), jenis: Set(jenis.to_string()),
            tanggal_mulai: Set(mulai.to_string()), tanggal_selesai: Set(selesai.to_string()),
            alasan: Set(alasan.to_string()), status: Set(status_awal.to_string()),
            nama_snapshot: Set(Some(nama_snapshot.to_string())), divisi_snapshot: Set(Some(divisi_snapshot.to_string())),
            jenis_cuti_id: Set(jenis_cuti_id), jumlah_hari: Set(jumlah_hari),
            saldo_dikonsumsi: Set(false),
            ..Default::default()
        }.insert(&self.db).await
    }
    /// Tandai saldo sudah dikonsumsi (atau dikembalikan) — menjaga
    /// efek samping persetujuan final tetap idempotent.
    pub async fn set_saldo_dikonsumsi(&self, id: i32, dikonsumsi: bool) -> Result<(), DbErr> {
        let Some(m) = self.find_by_id(id).await? else { return Ok(()) };
        let mut a: cuti::ActiveModel = m.into();
        a.saldo_dikonsumsi = Set(dikonsumsi);
        a.update(&self.db).await?;
        Ok(())
    }
    /// Semua pengajuan yang masih menunggu di tingkat mana pun.
    pub async fn list_menunggu(&self) -> Result<Vec<cuti::Model>, DbErr> {
        cuti::Entity::find()
            .filter(cuti::Column::Status.is_in(["MENUNGGU_ATASAN", "MENUNGGU_HR", "Menunggu"]))
            .order_by_asc(cuti::Column::Id).all(&self.db).await
    }
    /// Pengajuan berstatus menunggu milik karyawan untuk satu jenis
    /// pada tahun tertentu — untuk menghitung hari yang sedang
    /// "dipesan" terhadap saldo (belum terpakai resmi).
    pub async fn list_menunggu_karyawan_jenis(&self, karyawan_id: i32, jenis_cuti_id: i32, tahun: i32) -> Result<Vec<cuti::Model>, DbErr> {
        cuti::Entity::find()
            .filter(cuti::Column::KaryawanId.eq(karyawan_id))
            .filter(cuti::Column::JenisCutiId.eq(jenis_cuti_id))
            .filter(cuti::Column::TanggalMulai.like(format!("{tahun}%")))
            .filter(cuti::Column::Status.is_in(["MENUNGGU_ATASAN", "MENUNGGU_HR", "Menunggu"]))
            .order_by_asc(cuti::Column::Id).all(&self.db).await
    }
    /// Petakan SATU baris lama ke master jenis + isi jumlah hari
    /// terhitungnya (langkah data aplikasi setelah master ter-seed).
    pub async fn petakan_jenis(&self, id: i32, jenis_cuti_id: i32, jumlah_hari: f64) -> Result<(), DbErr> {
        let Some(m) = self.find_by_id(id).await? else { return Ok(()) };
        let mut a: cuti::ActiveModel = m.into();
        a.jenis_cuti_id = Set(Some(jenis_cuti_id));
        a.jumlah_hari = Set(Some(jumlah_hari));
        a.update(&self.db).await?;
        Ok(())
    }
    pub async fn list_jenis_null(&self) -> Result<Vec<cuti::Model>, DbErr> {
        cuti::Entity::find()
            .filter(cuti::Column::JenisCutiId.is_null())
            .all(&self.db).await
    }
    /// Baris Disetujui yang saldonya belum dikonsumsi — dikonsumsi
    /// satu kali oleh langkah data aplikasi (idempotent via flag).
    pub async fn list_disetujui_belum_konsumsi(&self) -> Result<Vec<cuti::Model>, DbErr> {
        cuti::Entity::find()
            .filter(cuti::Column::Status.eq("Disetujui"))
            .filter(cuti::Column::SaldoDikonsumsi.eq(false))
            .filter(cuti::Column::JenisCutiId.is_not_null())
            .all(&self.db).await
    }
    pub async fn update_status(&self, id: i32, status: &str) -> Result<Option<cuti::Model>, DbErr> {
        let Some(m) = self.find_by_id(id).await? else { return Ok(None) };
        let mut a: cuti::ActiveModel = m.into();
        a.status = Set(status.to_string());
        Ok(Some(a.update(&self.db).await?))
    }
}
