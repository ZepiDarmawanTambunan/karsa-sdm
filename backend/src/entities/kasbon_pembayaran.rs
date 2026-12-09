use sea_orm::entity::prelude::*;
use serde::{Deserialize, Serialize};

/// Pembayaran kasbon lewat potongan payroll (migrasi 016). Satu
/// baris per (kasbon, payroll) — UNIQUE di database — sehingga
/// generate ulang payroll tidak pernah menggandakan potongan.
#[derive(Clone, Debug, PartialEq, DeriveEntityModel, Serialize, Deserialize)]
#[sea_orm(table_name = "kasbon_pembayaran")]
pub struct Model {
    #[sea_orm(primary_key)]
    pub id: i32,
    pub kasbon_id: i32,
    pub payroll_id: i32,
    pub nominal: i64,
    pub dibuat_pada: String,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

impl ActiveModelBehavior for ActiveModel {}
