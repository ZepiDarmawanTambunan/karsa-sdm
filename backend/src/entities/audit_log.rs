use sea_orm::entity::prelude::*;
use serde::{Deserialize, Serialize};

/// Audit log aksi penting (migrasi 017), ditulis lapisan Service.
/// pengguna_snapshot adalah teks nama pelaku saat aksi terjadi.
/// Baris audit tidak pernah diubah/dihapus lewat API.
#[derive(Clone, Debug, PartialEq, DeriveEntityModel, Serialize, Deserialize)]
#[sea_orm(table_name = "audit_log")]
pub struct Model {
    #[sea_orm(primary_key)]
    pub id: i32,
    pub dibuat_pada: String,
    pub pengguna_id: Option<i32>,
    pub pengguna_snapshot: Option<String>,
    pub aksi: String,
    pub entitas: String,
    pub entitas_id: Option<i32>,
    pub ringkasan: String,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

impl ActiveModelBehavior for ActiveModel {}
