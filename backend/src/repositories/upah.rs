use crate::entities::upah_minimum;
use sea_orm::*;

/// Repository upah minimum UMP/UMK (migrasi 014). Baris
/// dinonaktifkan, tidak dihapus.
#[derive(Clone)]
pub struct UpahMinimumRepository { db: DatabaseConnection }
impl UpahMinimumRepository {
    pub fn new(db: DatabaseConnection) -> Self { Self { db } }

    pub async fn list(&self, tahun: Option<i32>, hanya_aktif: bool) -> Result<Vec<upah_minimum::Model>, DbErr> {
        let mut q = upah_minimum::Entity::find();
        if hanya_aktif { q = q.filter(upah_minimum::Column::Aktif.eq(true)); }
        if let Some(t) = tahun { q = q.filter(upah_minimum::Column::Tahun.eq(t)); }
        q.order_by_asc(upah_minimum::Column::Provinsi)
            .order_by_asc(upah_minimum::Column::KabupatenKota)
            .order_by_desc(upah_minimum::Column::Tahun)
            .order_by_asc(upah_minimum::Column::Id).all(&self.db).await
    }
    pub async fn find_by_id(&self, id: i32) -> Result<Option<upah_minimum::Model>, DbErr> {
        upah_minimum::Entity::find_by_id(id).one(&self.db).await
    }
    /// Cari baris yang sama persis wilayah + tahunnya (termasuk yang
    /// nonaktif) untuk cek duplikat: kabupaten_kota dibandingkan
    /// sebagai nilai opsional (NULL cocok dengan NULL).
    pub async fn find_wilayah(&self, provinsi: &str, kabupaten_kota: Option<&str>, tahun: i32) -> Result<Option<upah_minimum::Model>, DbErr> {
        let mut q = upah_minimum::Entity::find()
            .filter(upah_minimum::Column::Provinsi.eq(provinsi))
            .filter(upah_minimum::Column::Tahun.eq(tahun));
        q = match kabupaten_kota {
            Some(k) => q.filter(upah_minimum::Column::KabupatenKota.eq(k)),
            None => q.filter(upah_minimum::Column::KabupatenKota.is_null()),
        };
        q.one(&self.db).await
    }
    pub async fn create(&self, provinsi: &str, kabupaten_kota: Option<&str>, tahun: i32, nilai: i64, sekarang: &str) -> Result<upah_minimum::Model, DbErr> {
        upah_minimum::ActiveModel {
            provinsi: Set(provinsi.to_string()),
            kabupaten_kota: Set(kabupaten_kota.map(|s| s.to_string())),
            tahun: Set(tahun), nilai: Set(nilai), aktif: Set(true),
            dibuat_pada: Set(sekarang.to_string()), diubah_pada: Set(sekarang.to_string()),
            ..Default::default()
        }.insert(&self.db).await
    }
    pub async fn update(&self, id: i32, provinsi: &str, kabupaten_kota: Option<&str>, tahun: i32, nilai: i64, sekarang: &str) -> Result<Option<upah_minimum::Model>, DbErr> {
        let Some(m) = self.find_by_id(id).await? else { return Ok(None) };
        let mut a: upah_minimum::ActiveModel = m.into();
        a.provinsi = Set(provinsi.to_string());
        a.kabupaten_kota = Set(kabupaten_kota.map(|s| s.to_string()));
        a.tahun = Set(tahun); a.nilai = Set(nilai);
        a.diubah_pada = Set(sekarang.to_string());
        Ok(Some(a.update(&self.db).await?))
    }
    pub async fn set_aktif(&self, id: i32, aktif: bool, sekarang: &str) -> Result<Option<upah_minimum::Model>, DbErr> {
        let Some(m) = self.find_by_id(id).await? else { return Ok(None) };
        let mut a: upah_minimum::ActiveModel = m.into();
        a.aktif = Set(aktif);
        a.diubah_pada = Set(sekarang.to_string());
        Ok(Some(a.update(&self.db).await?))
    }
    /// Daftar provinsi distinct dari baris AKTIF (untuk pemilih
    /// provinsi pada form karyawan) — dinamis dari data master.
    pub async fn list_provinsi(&self) -> Result<Vec<String>, DbErr> {
        let rows = upah_minimum::Entity::find()
            .filter(upah_minimum::Column::Aktif.eq(true))
            .order_by_asc(upah_minimum::Column::Provinsi).all(&self.db).await?;
        let mut out: Vec<String> = Vec::new();
        for r in rows { if !out.contains(&r.provinsi) { out.push(r.provinsi); } }
        Ok(out)
    }
}
