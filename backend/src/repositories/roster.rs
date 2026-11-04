use crate::entities::roster;
use sea_orm::*;

#[derive(Clone)]
pub struct RosterRepository { db: DatabaseConnection }
impl RosterRepository {
    pub fn new(db: DatabaseConnection) -> Self { Self { db } }
    pub async fn list(&self, dari: Option<&str>, sampai: Option<&str>, karyawan_id: Option<i32>) -> Result<Vec<roster::Model>, DbErr> {
        let mut q = roster::Entity::find();
        if let Some(d) = dari { if !d.is_empty() { q = q.filter(roster::Column::Tanggal.gte(d)); } }
        if let Some(s) = sampai { if !s.is_empty() { q = q.filter(roster::Column::Tanggal.lte(s)); } }
        if let Some(k) = karyawan_id { q = q.filter(roster::Column::KaryawanId.eq(k)); }
        q.order_by_asc(roster::Column::Tanggal).order_by_asc(roster::Column::Id).all(&self.db).await
    }
    pub async fn find_by_id(&self, id: i32) -> Result<Option<roster::Model>, DbErr> {
        roster::Entity::find_by_id(id).one(&self.db).await
    }
    pub async fn find_by_karyawan_tanggal(&self, karyawan_id: i32, tanggal: &str) -> Result<Option<roster::Model>, DbErr> {
        roster::Entity::find()
            .filter(roster::Column::KaryawanId.eq(karyawan_id))
            .filter(roster::Column::Tanggal.eq(tanggal)).one(&self.db).await
    }
    pub async fn count(&self) -> Result<u64, DbErr> { roster::Entity::find().count(&self.db).await }
    /// Pasang roster. Satu karyawan satu jadwal per tanggal: bila
    /// pasangan (karyawan, tanggal) sudah ada, shift-nya DIGANTI
    /// (upsert) — bukan galat, supaya koreksi jadwal tidak berbelit.
    pub async fn upsert(&self, karyawan_id: i32, tanggal: &str, jam_kerja_id: i32) -> Result<roster::Model, DbErr> {
        if let Some(m) = self.find_by_karyawan_tanggal(karyawan_id, tanggal).await? {
            let mut a: roster::ActiveModel = m.into();
            a.jam_kerja_id = Set(jam_kerja_id);
            return a.update(&self.db).await;
        }
        roster::ActiveModel {
            karyawan_id: Set(karyawan_id), tanggal: Set(tanggal.to_string()),
            jam_kerja_id: Set(jam_kerja_id), ..Default::default()
        }.insert(&self.db).await
    }
    /// Roster adalah jadwal KE DEPAN (bukan riwayat) — boleh dihapus.
    pub async fn delete(&self, id: i32) -> Result<bool, DbErr> {
        Ok(roster::Entity::delete_by_id(id).exec(&self.db).await?.rows_affected > 0)
    }
}
