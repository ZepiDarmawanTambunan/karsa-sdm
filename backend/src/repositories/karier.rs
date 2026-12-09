use crate::entities::{riwayat_karier, surat_peringatan};
use sea_orm::*;

/// Repository riwayat karier & surat peringatan (migrasi 015).
#[derive(Clone)]
pub struct KarierRepository { db: DatabaseConnection }
impl KarierRepository {
    pub fn new(db: DatabaseConnection) -> Self { Self { db } }

    // ---------- Riwayat karier ----------
    pub async fn list_karier(&self, karyawan_id: i32) -> Result<Vec<riwayat_karier::Model>, DbErr> {
        riwayat_karier::Entity::find()
            .filter(riwayat_karier::Column::KaryawanId.eq(karyawan_id))
            .order_by_desc(riwayat_karier::Column::TanggalEfektif)
            .order_by_desc(riwayat_karier::Column::Id).all(&self.db).await
    }
    pub async fn find_karier(&self, id: i32) -> Result<Option<riwayat_karier::Model>, DbErr> {
        riwayat_karier::Entity::find_by_id(id).one(&self.db).await
    }
    #[allow(clippy::too_many_arguments)]
    pub async fn create_karier(&self, karyawan_id: i32, tanggal_efektif: &str, jenis: &str, dari: Option<&str>, ke: Option<&str>, keterangan: Option<&str>, sekarang: &str) -> Result<riwayat_karier::Model, DbErr> {
        riwayat_karier::ActiveModel {
            karyawan_id: Set(karyawan_id), tanggal_efektif: Set(tanggal_efektif.to_string()),
            jenis: Set(jenis.to_string()),
            dari_snapshot: Set(dari.map(|s| s.to_string())), ke_snapshot: Set(ke.map(|s| s.to_string())),
            keterangan: Set(keterangan.map(|s| s.to_string())),
            dibuat_pada: Set(sekarang.to_string()), diubah_pada: Set(sekarang.to_string()),
            ..Default::default()
        }.insert(&self.db).await
    }
    #[allow(clippy::too_many_arguments)]
    pub async fn update_karier(&self, id: i32, tanggal_efektif: &str, jenis: &str, dari: Option<&str>, ke: Option<&str>, keterangan: Option<&str>, sekarang: &str) -> Result<Option<riwayat_karier::Model>, DbErr> {
        let Some(m) = self.find_karier(id).await? else { return Ok(None) };
        let mut a: riwayat_karier::ActiveModel = m.into();
        a.tanggal_efektif = Set(tanggal_efektif.to_string());
        a.jenis = Set(jenis.to_string());
        a.dari_snapshot = Set(dari.map(|s| s.to_string()));
        a.ke_snapshot = Set(ke.map(|s| s.to_string()));
        a.keterangan = Set(keterangan.map(|s| s.to_string()));
        a.diubah_pada = Set(sekarang.to_string());
        Ok(Some(a.update(&self.db).await?))
    }

    // ---------- Surat peringatan ----------
    pub async fn list_sp(&self, karyawan_id: i32) -> Result<Vec<surat_peringatan::Model>, DbErr> {
        surat_peringatan::Entity::find()
            .filter(surat_peringatan::Column::KaryawanId.eq(karyawan_id))
            .order_by_desc(surat_peringatan::Column::Tanggal)
            .order_by_desc(surat_peringatan::Column::Id).all(&self.db).await
    }
    pub async fn find_sp(&self, id: i32) -> Result<Option<surat_peringatan::Model>, DbErr> {
        surat_peringatan::Entity::find_by_id(id).one(&self.db).await
    }
    /// Semua SP berstatus tersimpan AKTIF yang masa berlakunya
    /// belum lewat pada tanggal acuan (untuk widget dashboard).
    pub async fn list_sp_berlaku(&self, hari_ini: &str) -> Result<Vec<surat_peringatan::Model>, DbErr> {
        surat_peringatan::Entity::find()
            .filter(surat_peringatan::Column::Status.eq("AKTIF"))
            .filter(surat_peringatan::Column::BerlakuSampai.gte(hari_ini))
            .order_by_asc(surat_peringatan::Column::BerlakuSampai)
            .order_by_asc(surat_peringatan::Column::Id).all(&self.db).await
    }
    pub async fn create_sp(&self, karyawan_id: i32, tingkat: &str, tanggal: &str, alasan: &str, berlaku_sampai: &str, sekarang: &str) -> Result<surat_peringatan::Model, DbErr> {
        surat_peringatan::ActiveModel {
            karyawan_id: Set(karyawan_id), tingkat: Set(tingkat.to_string()),
            tanggal: Set(tanggal.to_string()), alasan: Set(alasan.to_string()),
            berlaku_sampai: Set(berlaku_sampai.to_string()), status: Set("AKTIF".to_string()),
            dibuat_pada: Set(sekarang.to_string()), diubah_pada: Set(sekarang.to_string()),
            ..Default::default()
        }.insert(&self.db).await
    }
    pub async fn update_sp(&self, id: i32, tingkat: &str, tanggal: &str, alasan: &str, berlaku_sampai: &str, sekarang: &str) -> Result<Option<surat_peringatan::Model>, DbErr> {
        let Some(m) = self.find_sp(id).await? else { return Ok(None) };
        let mut a: surat_peringatan::ActiveModel = m.into();
        a.tingkat = Set(tingkat.to_string());
        a.tanggal = Set(tanggal.to_string());
        a.alasan = Set(alasan.to_string());
        a.berlaku_sampai = Set(berlaku_sampai.to_string());
        a.diubah_pada = Set(sekarang.to_string());
        Ok(Some(a.update(&self.db).await?))
    }
    pub async fn set_status_sp(&self, id: i32, status: &str, sekarang: &str) -> Result<Option<surat_peringatan::Model>, DbErr> {
        let Some(m) = self.find_sp(id).await? else { return Ok(None) };
        let mut a: surat_peringatan::ActiveModel = m.into();
        a.status = Set(status.to_string());
        a.diubah_pada = Set(sekarang.to_string());
        Ok(Some(a.update(&self.db).await?))
    }
}
