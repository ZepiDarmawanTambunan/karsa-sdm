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
    /// pengajuan dibuat (migrasi 002).
    pub async fn create(&self, karyawan_id: i32, jenis: &str, mulai: &str, selesai: &str, alasan: &str, nama_snapshot: &str, divisi_snapshot: &str) -> Result<cuti::Model, DbErr> {
        cuti::ActiveModel {
            karyawan_id: Set(karyawan_id), jenis: Set(jenis.to_string()),
            tanggal_mulai: Set(mulai.to_string()), tanggal_selesai: Set(selesai.to_string()),
            alasan: Set(alasan.to_string()), status: Set("Menunggu".to_string()),
            nama_snapshot: Set(Some(nama_snapshot.to_string())), divisi_snapshot: Set(Some(divisi_snapshot.to_string())),
            ..Default::default()
        }.insert(&self.db).await
    }
    pub async fn update_status(&self, id: i32, status: &str) -> Result<Option<cuti::Model>, DbErr> {
        let Some(m) = self.find_by_id(id).await? else { return Ok(None) };
        let mut a: cuti::ActiveModel = m.into();
        a.status = Set(status.to_string());
        Ok(Some(a.update(&self.db).await?))
    }
}
