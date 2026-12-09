use sea_orm::entity::prelude::*;
use serde::{Deserialize, Serialize};

/// Cabang sebagai MASTER DATA lokasi kerja (migrasi 018) — ringan,
/// BUKAN multi-tenant: tidak ada isolasi data antar cabang.
/// Cabang tidak dihapus — dinonaktifkan.
#[derive(Clone, Debug, PartialEq, DeriveEntityModel, Serialize, Deserialize)]
#[sea_orm(table_name = "cabang")]
pub struct Model {
    #[sea_orm(primary_key)]
    pub id: i32,
    pub nama: String,
    pub kota: String,
    pub alamat: Option<String>,
    pub aktif: bool,
    pub dibuat_pada: String,
    pub diubah_pada: String,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

impl ActiveModelBehavior for ActiveModel {}
