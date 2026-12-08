use sea_orm::entity::prelude::*;
use serde::{Deserialize, Serialize};

/// Segmen perhitungan lembur per pengali (migrasi 009) — snapshot
/// rincian: berapa jam pada pengali berapa menghasilkan berapa.
#[derive(Clone, Debug, PartialEq, DeriveEntityModel, Serialize, Deserialize)]
#[sea_orm(table_name = "lembur_segm")]
pub struct Model {
    #[sea_orm(primary_key)]
    pub id: i32,
    pub lembur_id: i32,
    pub pengali: f64,
    pub jam: f64,
    pub jumlah: i64,
    pub urutan: i32,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

impl ActiveModelBehavior for ActiveModel {}
