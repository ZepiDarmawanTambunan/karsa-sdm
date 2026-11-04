use sea_orm::entity::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, DeriveEntityModel, Serialize, Deserialize)]
#[sea_orm(table_name = "users")]
pub struct Model {
    #[sea_orm(primary_key)]
    pub id: i32,
    pub nama: String,
    pub email: String,
    pub password_hash: String,
    pub peran: String,
    pub karyawan_id: Option<i32>,
    // Status akun (migrasi 003): akun TIDAK dihapus — dinonaktifkan.
    // Akun nonaktif tidak bisa login dan token lamanya langsung mati.
    pub aktif: bool,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

impl ActiveModelBehavior for ActiveModel {}
