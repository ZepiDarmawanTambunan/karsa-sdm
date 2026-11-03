use crate::entities::{kandidat, lowongan};
use crate::models::{KandidatInput, LowonganInput};
use sea_orm::*;

#[derive(Clone)]
pub struct LowonganRepository { db: DatabaseConnection }
impl LowonganRepository {
    pub fn new(db: DatabaseConnection) -> Self { Self { db } }
    pub async fn list(&self) -> Result<Vec<lowongan::Model>, DbErr> {
        lowongan::Entity::find().order_by_asc(lowongan::Column::Id).all(&self.db).await
    }
    pub async fn find_by_id(&self, id: i32) -> Result<Option<lowongan::Model>, DbErr> {
        lowongan::Entity::find_by_id(id).one(&self.db).await
    }
    pub async fn count_by_status(&self, status: &str) -> Result<u64, DbErr> {
        lowongan::Entity::find().filter(lowongan::Column::Status.eq(status)).count(&self.db).await
    }
    pub async fn create(&self, i: &LowonganInput) -> Result<lowongan::Model, DbErr> {
        lowongan::ActiveModel {
            posisi: Set(i.posisi.clone()), divisi: Set(i.divisi.clone()),
            penempatan: Set(i.penempatan.clone().unwrap_or_default()),
            status: Set(i.status.clone().unwrap_or_else(|| "Aktif".to_string())), ..Default::default()
        }.insert(&self.db).await
    }
    /// Perbarui data master lowongan (judul/divisi/penempatan/status).
    /// Riwayat kandidat TIDAK ikut berubah — kandidat menyimpan snapshot
    /// judul lowongan saat melamar (migrasi 002).
    pub async fn update(&self, id: i32, i: &LowonganInput) -> Result<Option<lowongan::Model>, DbErr> {
        let Some(m) = self.find_by_id(id).await? else { return Ok(None) };
        let mut a: lowongan::ActiveModel = m.into();
        a.posisi = Set(i.posisi.clone()); a.divisi = Set(i.divisi.clone());
        if let Some(p) = &i.penempatan { a.penempatan = Set(p.clone()); }
        if let Some(s) = &i.status { a.status = Set(s.clone()); }
        Ok(Some(a.update(&self.db).await?))
    }
}

#[derive(Clone)]
pub struct KandidatRepository { db: DatabaseConnection }
impl KandidatRepository {
    pub fn new(db: DatabaseConnection) -> Self { Self { db } }
    pub async fn list(&self, lowongan_id: Option<i32>) -> Result<Vec<kandidat::Model>, DbErr> {
        let mut q = kandidat::Entity::find();
        if let Some(l) = lowongan_id { q = q.filter(kandidat::Column::LowonganId.eq(l)); }
        q.order_by_asc(kandidat::Column::Id).all(&self.db).await
    }
    pub async fn find_by_id(&self, id: i32) -> Result<Option<kandidat::Model>, DbErr> {
        kandidat::Entity::find_by_id(id).one(&self.db).await
    }
    pub async fn count_by_lowongan(&self, lowongan_id: i32) -> Result<u64, DbErr> {
        kandidat::Entity::find().filter(kandidat::Column::LowonganId.eq(lowongan_id)).count(&self.db).await
    }
    /// Buat kandidat DENGAN snapshot judul (posisi) lowongan saat ia
    /// melamar (migrasi 002) — mengganti judul lowongan sesudahnya tidak
    /// mengubah riwayat lamaran.
    pub async fn create(&self, i: &KandidatInput, posisi_snapshot: &str) -> Result<kandidat::Model, DbErr> {
        kandidat::ActiveModel {
            nama: Set(i.nama.clone()), email: Set(i.email.clone()), telepon: Set(i.telepon.clone().unwrap_or_default()),
            lowongan_id: Set(i.lowongan_id), tahap: Set(i.tahap.clone().unwrap_or_else(|| "Melamar".to_string())),
            waktu_wawancara: Set(i.waktu_wawancara.clone()), posisi_snapshot: Set(Some(posisi_snapshot.to_string())),
            ..Default::default()
        }.insert(&self.db).await
    }
    pub async fn create_full(&self, nama: &str, email: &str, telepon: &str, lowongan_id: i32, tahap: &str, waktu: Option<String>, posisi_snapshot: &str) -> Result<kandidat::Model, DbErr> {
        let i = KandidatInput { nama: nama.into(), email: email.into(), telepon: Some(telepon.into()), lowongan_id, tahap: Some(tahap.into()), waktu_wawancara: waktu };
        self.create(&i, posisi_snapshot).await
    }
    pub async fn update_tahap(&self, id: i32, tahap: &str) -> Result<Option<kandidat::Model>, DbErr> {
        let Some(m) = self.find_by_id(id).await? else { return Ok(None) };
        let mut a: kandidat::ActiveModel = m.into();
        a.tahap = Set(tahap.to_string());
        Ok(Some(a.update(&self.db).await?))
    }
}
