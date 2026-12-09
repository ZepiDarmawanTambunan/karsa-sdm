use crate::entities::{alasan_phk, pesangon, ref_pesangon_band, ref_upmk_band};
use sea_orm::*;

/// Repository referensi PP 35/2021 + catatan pesangon (migrasi 020).
#[derive(Clone)]
pub struct PesangonRepository { db: DatabaseConnection }
impl PesangonRepository {
    pub fn new(db: DatabaseConnection) -> Self { Self { db } }

    pub async fn list_band_pesangon(&self) -> Result<Vec<ref_pesangon_band::Model>, DbErr> {
        ref_pesangon_band::Entity::find().order_by_asc(ref_pesangon_band::Column::MinBulan).all(&self.db).await
    }
    pub async fn list_band_upmk(&self) -> Result<Vec<ref_upmk_band::Model>, DbErr> {
        ref_upmk_band::Entity::find().order_by_asc(ref_upmk_band::Column::MinBulan).all(&self.db).await
    }
    pub async fn insert_band_pesangon(&self, min: i32, max: Option<i32>, jumlah: i32) -> Result<(), DbErr> {
        ref_pesangon_band::ActiveModel { min_bulan: Set(min), max_bulan: Set(max), jumlah_bulan: Set(jumlah), ..Default::default() }.insert(&self.db).await?;
        Ok(())
    }
    pub async fn insert_band_upmk(&self, min: i32, max: Option<i32>, jumlah: i32) -> Result<(), DbErr> {
        ref_upmk_band::ActiveModel { min_bulan: Set(min), max_bulan: Set(max), jumlah_bulan: Set(jumlah), ..Default::default() }.insert(&self.db).await?;
        Ok(())
    }
    pub async fn list_alasan(&self) -> Result<Vec<alasan_phk::Model>, DbErr> {
        alasan_phk::Entity::find().order_by_asc(alasan_phk::Column::Id).all(&self.db).await
    }
    pub async fn find_alasan_kode(&self, kode: &str) -> Result<Option<alasan_phk::Model>, DbErr> {
        alasan_phk::Entity::find().filter(alasan_phk::Column::Kode.eq(kode)).one(&self.db).await
    }
    pub async fn insert_alasan(&self, kode: &str, nama: &str, pp: f64, pu: f64, ket: Option<&str>) -> Result<(), DbErr> {
        alasan_phk::ActiveModel {
            kode: Set(kode.to_string()), nama: Set(nama.to_string()),
            pengali_pesangon: Set(pp), pengali_upmk: Set(pu),
            keterangan: Set(ket.map(|s| s.to_string())), aktif: Set(true),
            ..Default::default()
        }.insert(&self.db).await?;
        Ok(())
    }

    // ---------- Catatan pesangon ----------
    pub async fn list(&self, karyawan_id: Option<i32>) -> Result<Vec<pesangon::Model>, DbErr> {
        let mut q = pesangon::Entity::find();
        if let Some(k) = karyawan_id { q = q.filter(pesangon::Column::KaryawanId.eq(k)); }
        q.order_by_desc(pesangon::Column::Id).all(&self.db).await
    }
    pub async fn find(&self, id: i32) -> Result<Option<pesangon::Model>, DbErr> {
        pesangon::Entity::find_by_id(id).one(&self.db).await
    }
    #[allow(clippy::too_many_arguments)]
    pub async fn create(&self, b: &crate::services::pesangon::HasilPesangon, karyawan_id: i32, karyawan_nama: &str, tanggal_phk: &str, alasan_kode: &str, alasan_nama: &str, keterangan: Option<&str>, sekarang: &str) -> Result<pesangon::Model, DbErr> {
        pesangon::ActiveModel {
            karyawan_id: Set(karyawan_id), karyawan_nama: Set(karyawan_nama.to_string()),
            tanggal_phk: Set(tanggal_phk.to_string()),
            alasan_kode: Set(alasan_kode.to_string()), alasan_nama: Set(alasan_nama.to_string()),
            pengali_pesangon: Set(b.pengali_pesangon), pengali_upmk: Set(b.pengali_upmk),
            masa_kerja_bulan: Set(b.masa_kerja_bulan), upah_sebulan: Set(b.upah_sebulan),
            bulan_pesangon: Set(b.bulan_pesangon), nominal_pesangon: Set(b.nominal_pesangon),
            bulan_upmk: Set(b.bulan_upmk), nominal_upmk: Set(b.nominal_upmk),
            penggantian_hak: Set(b.penggantian_hak), total: Set(b.total),
            status: Set("RENCANA".to_string()),
            keterangan: Set(keterangan.map(|s| s.to_string())),
            dibuat_pada: Set(sekarang.to_string()), diubah_pada: Set(sekarang.to_string()),
            ..Default::default()
        }.insert(&self.db).await
    }
    pub async fn set_status(&self, id: i32, status: &str, sekarang: &str) -> Result<Option<pesangon::Model>, DbErr> {
        let Some(m) = self.find(id).await? else { return Ok(None) };
        let mut a: pesangon::ActiveModel = m.into();
        a.status = Set(status.to_string());
        a.diubah_pada = Set(sekarang.to_string());
        Ok(Some(a.update(&self.db).await?))
    }
}
