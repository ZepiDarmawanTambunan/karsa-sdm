use crate::entities::permintaan_pdp;
use sea_orm::*;

/// Repository permintaan hak subjek data UU PDP (migrasi 022).
#[derive(Clone)]
pub struct PdpRepository { db: DatabaseConnection }
impl PdpRepository {
    pub fn new(db: DatabaseConnection) -> Self { Self { db } }

    pub async fn list(&self, status: Option<&str>) -> Result<Vec<permintaan_pdp::Model>, DbErr> {
        let mut q = permintaan_pdp::Entity::find();
        if let Some(s) = status { if !s.is_empty() { q = q.filter(permintaan_pdp::Column::Status.eq(s)); } }
        q.order_by_desc(permintaan_pdp::Column::Id).all(&self.db).await
    }
    pub async fn find(&self, id: i32) -> Result<Option<permintaan_pdp::Model>, DbErr> {
        permintaan_pdp::Entity::find_by_id(id).one(&self.db).await
    }
    #[allow(clippy::too_many_arguments)]
    pub async fn create(&self, karyawan_id: Option<i32>, subjek: &str, jenis: &str, tanggal: &str, keterangan: Option<&str>, sekarang: &str) -> Result<permintaan_pdp::Model, DbErr> {
        permintaan_pdp::ActiveModel {
            karyawan_id: Set(karyawan_id), subjek_nama: Set(subjek.to_string()),
            jenis: Set(jenis.to_string()), tanggal: Set(tanggal.to_string()),
            keterangan: Set(keterangan.map(|s| s.to_string())),
            status: Set("MENUNGGU".to_string()), ditangani_oleh: Set(None), tanggal_selesai: Set(None),
            dibuat_pada: Set(sekarang.to_string()), diubah_pada: Set(sekarang.to_string()),
            ..Default::default()
        }.insert(&self.db).await
    }
    pub async fn update_status(&self, id: i32, status: &str, penangan: Option<&str>, tanggal_selesai: Option<&str>, sekarang: &str) -> Result<Option<permintaan_pdp::Model>, DbErr> {
        let Some(m) = self.find(id).await? else { return Ok(None) };
        let mut a: permintaan_pdp::ActiveModel = m.into();
        a.status = Set(status.to_string());
        if penangan.is_some() { a.ditangani_oleh = Set(penangan.map(|s| s.to_string())); }
        a.tanggal_selesai = Set(tanggal_selesai.map(|s| s.to_string()));
        a.diubah_pada = Set(sekarang.to_string());
        Ok(Some(a.update(&self.db).await?))
    }
    pub async fn count_menunggu(&self) -> Result<u64, DbErr> {
        permintaan_pdp::Entity::find().filter(permintaan_pdp::Column::Status.eq("MENUNGGU")).count(&self.db).await
    }
}
