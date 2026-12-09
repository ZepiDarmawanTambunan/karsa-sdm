use sea_orm::entity::prelude::*;
use serde::{Deserialize, Serialize};

/// Catatan perhitungan pesangon PHK (migrasi 020) — seluruh angka
/// & teks adalah SNAPSHOT saat perhitungan disimpan; perubahan
/// referensi/gaji sesudahnya tidak mengubah catatan ini.
/// Status: RENCANA / TERBAYAR. Tidak ada hapus fisik.
#[derive(Clone, Debug, PartialEq, DeriveEntityModel, Serialize, Deserialize)]
#[sea_orm(table_name = "pesangon")]
pub struct Model {
    #[sea_orm(primary_key)]
    pub id: i32,
    pub karyawan_id: i32,
    pub karyawan_nama: String,
    pub tanggal_phk: String,
    pub alasan_kode: String,
    pub alasan_nama: String,
    pub pengali_pesangon: f64,
    pub pengali_upmk: f64,
    pub masa_kerja_bulan: i32,
    pub upah_sebulan: i64,
    pub bulan_pesangon: i32,
    pub nominal_pesangon: i64,
    pub bulan_upmk: i32,
    pub nominal_upmk: i64,
    pub penggantian_hak: i64,
    pub total: i64,
    pub status: String,
    pub keterangan: Option<String>,
    pub dibuat_pada: String,
    pub diubah_pada: String,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

impl ActiveModelBehavior for ActiveModel {}
