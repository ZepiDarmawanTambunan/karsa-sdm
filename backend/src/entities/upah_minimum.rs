use sea_orm::entity::prelude::*;
use serde::{Deserialize, Serialize};

/// Upah minimum (UMP/UMK) sebagai MASTER DATA (migrasi 014).
/// kabupaten_kota NULL = UMP tingkat provinsi; terisi = UMK
/// kabupaten/kota itu. Baris dinonaktifkan, tidak dihapus.
#[derive(Clone, Debug, PartialEq, DeriveEntityModel, Serialize, Deserialize)]
#[sea_orm(table_name = "upah_minimum")]
pub struct Model {
    #[sea_orm(primary_key)]
    pub id: i32,
    pub provinsi: String,
    pub kabupaten_kota: Option<String>,
    pub tahun: i32,
    pub nilai: i64,
    pub aktif: bool,
    pub dibuat_pada: String,
    pub diubah_pada: String,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

impl ActiveModelBehavior for ActiveModel {}
