use sea_orm::entity::prelude::*;
use serde::{Deserialize, Serialize};

/// Master kategori klaim (migrasi 016) — daftar ringan yang dapat
/// ditambah Admin HR. Kategori dinonaktifkan, tidak dihapus; klaim
/// menyimpan snapshot teks namanya.
#[derive(Clone, Debug, PartialEq, DeriveEntityModel, Serialize, Deserialize)]
#[sea_orm(table_name = "kategori_klaim")]
pub struct Model {
    #[sea_orm(primary_key)]
    pub id: i32,
    pub nama: String,
    pub aktif: bool,
    pub dibuat_pada: String,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

impl ActiveModelBehavior for ActiveModel {}
