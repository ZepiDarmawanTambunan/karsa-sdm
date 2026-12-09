use crate::entities::cabang;
use sea_orm::*;

/// Repository cabang (migrasi 018) — master data ringan.
#[derive(Clone)]
pub struct CabangRepository { db: DatabaseConnection }
impl CabangRepository {
    pub fn new(db: DatabaseConnection) -> Self { Self { db } }

    pub async fn list(&self) -> Result<Vec<cabang::Model>, DbErr> {
        cabang::Entity::find().order_by_asc(cabang::Column::Nama).all(&self.db).await
    }
    pub async fn find_by_id(&self, id: i32) -> Result<Option<cabang::Model>, DbErr> {
        cabang::Entity::find_by_id(id).one(&self.db).await
    }
    pub async fn create(&self, nama: &str, kota: &str, alamat: Option<&str>, sekarang: &str) -> Result<cabang::Model, DbErr> {
        cabang::ActiveModel {
            nama: Set(nama.to_string()), kota: Set(kota.to_string()),
            alamat: Set(alamat.map(|s| s.to_string())), aktif: Set(true),
            dibuat_pada: Set(sekarang.to_string()), diubah_pada: Set(sekarang.to_string()),
            ..Default::default()
        }.insert(&self.db).await
    }
    pub async fn update(&self, id: i32, nama: &str, kota: &str, alamat: Option<&str>, sekarang: &str) -> Result<Option<cabang::Model>, DbErr> {
        let Some(m) = self.find_by_id(id).await? else { return Ok(None) };
        let mut a: cabang::ActiveModel = m.into();
        a.nama = Set(nama.to_string());
        a.kota = Set(kota.to_string());
        a.alamat = Set(alamat.map(|s| s.to_string()));
        a.diubah_pada = Set(sekarang.to_string());
        Ok(Some(a.update(&self.db).await?))
    }
    pub async fn set_aktif(&self, id: i32, aktif: bool, sekarang: &str) -> Result<Option<cabang::Model>, DbErr> {
        let Some(m) = self.find_by_id(id).await? else { return Ok(None) };
        let mut a: cabang::ActiveModel = m.into();
        a.aktif = Set(aktif);
        a.diubah_pada = Set(sekarang.to_string());
        Ok(Some(a.update(&self.db).await?))
    }
}
