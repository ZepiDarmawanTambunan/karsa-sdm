use crate::entities::kinerja;
use crate::models::KinerjaInput;
use sea_orm::*;

#[derive(Clone)]
pub struct KinerjaRepository { db: DatabaseConnection }
impl KinerjaRepository {
    pub fn new(db: DatabaseConnection) -> Self { Self { db } }
    pub async fn list(&self, periode: Option<&str>) -> Result<Vec<kinerja::Model>, DbErr> {
        let mut q = kinerja::Entity::find();
        if let Some(p) = periode { if !p.is_empty() { q = q.filter(kinerja::Column::Periode.eq(p)); } }
        q.order_by_asc(kinerja::Column::Id).all(&self.db).await
    }
    /// Buat penilaian DENGAN snapshot nama/divisi/jabatan karyawan pada
    /// periode penilaian itu (migrasi 002).
    pub async fn create(&self, i: &KinerjaInput, nama_snapshot: &str, divisi_snapshot: &str, jabatan_snapshot: &str) -> Result<kinerja::Model, DbErr> {
        kinerja::ActiveModel {
            karyawan_id: Set(i.karyawan_id), periode: Set(i.periode.clone()), skor: Set(i.skor),
            catatan: Set(i.catatan.clone().unwrap_or_default()),
            nama_snapshot: Set(Some(nama_snapshot.to_string())), divisi_snapshot: Set(Some(divisi_snapshot.to_string())),
            jabatan_snapshot: Set(Some(jabatan_snapshot.to_string())), ..Default::default()
        }.insert(&self.db).await
    }
}
