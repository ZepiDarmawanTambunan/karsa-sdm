use crate::entities::perintah_lembur;
use sea_orm::*;

/// Repository perintah lembur / SPL digital (migrasi 024). Perintah
/// tidak dihapus: status berubah AKTIF -> TERPAKAI / DIBATALKAN.
#[derive(Clone)]
pub struct PerintahLemburRepository { db: DatabaseConnection }
impl PerintahLemburRepository {
    pub fn new(db: DatabaseConnection) -> Self { Self { db } }

    pub async fn list(&self, karyawan_id: Option<i32>, status: Option<&str>) -> Result<Vec<perintah_lembur::Model>, DbErr> {
        let mut q = perintah_lembur::Entity::find();
        if let Some(k) = karyawan_id { q = q.filter(perintah_lembur::Column::KaryawanId.eq(k)); }
        if let Some(s) = status { if !s.is_empty() { q = q.filter(perintah_lembur::Column::Status.eq(s)); } }
        q.order_by_desc(perintah_lembur::Column::Tanggal).order_by_asc(perintah_lembur::Column::Id).all(&self.db).await
    }
    pub async fn find_by_id(&self, id: i32) -> Result<Option<perintah_lembur::Model>, DbErr> {
        perintah_lembur::Entity::find_by_id(id).one(&self.db).await
    }
    /// Perintah AKTIF untuk karyawan pada tanggal itu (acuan mode
    /// PERINTAH: pengajuan tanpa perintah aktif ditolak).
    pub async fn find_aktif(&self, karyawan_id: i32, tanggal: &str) -> Result<Vec<perintah_lembur::Model>, DbErr> {
        perintah_lembur::Entity::find()
            .filter(perintah_lembur::Column::KaryawanId.eq(karyawan_id))
            .filter(perintah_lembur::Column::Tanggal.eq(tanggal))
            .filter(perintah_lembur::Column::Status.eq("AKTIF"))
            .order_by_asc(perintah_lembur::Column::Id).all(&self.db).await
    }
    #[allow(clippy::too_many_arguments)]
    pub async fn create(&self, karyawan_id: i32, tanggal: &str, jam_mulai: &str, jam_selesai: &str, tugas: &str, dibuat_oleh_id: Option<i32>, dibuat_oleh_nama: Option<&str>, sekarang: &str) -> Result<perintah_lembur::Model, DbErr> {
        perintah_lembur::ActiveModel {
            karyawan_id: Set(karyawan_id), tanggal: Set(tanggal.to_string()),
            jam_mulai_rencana: Set(jam_mulai.to_string()), jam_selesai_rencana: Set(jam_selesai.to_string()),
            tugas: Set(tugas.to_string()),
            dibuat_oleh_id: Set(dibuat_oleh_id), dibuat_oleh_nama: Set(dibuat_oleh_nama.map(|s| s.to_string())),
            status: Set("AKTIF".to_string()),
            dibuat_pada: Set(sekarang.to_string()), diubah_pada: Set(sekarang.to_string()),
            ..Default::default()
        }.insert(&self.db).await
    }
    pub async fn update_status(&self, id: i32, status: &str, diubah_pada: &str) -> Result<Option<perintah_lembur::Model>, DbErr> {
        let Some(m) = self.find_by_id(id).await? else { return Ok(None) };
        let mut a: perintah_lembur::ActiveModel = m.into();
        a.status = Set(status.to_string());
        a.diubah_pada = Set(diubah_pada.to_string());
        Ok(Some(a.update(&self.db).await?))
    }
}
