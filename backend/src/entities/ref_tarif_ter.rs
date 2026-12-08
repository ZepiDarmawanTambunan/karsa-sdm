use sea_orm::entity::prelude::*;
use serde::{Deserialize, Serialize};

/// Lapisan Tarif Efektif Rata-rata (TER) bulanan per kategori
/// (DATA — Lampiran PP 58/2023 jo. PMK 168/2023).
/// batas_atas NULL = lapisan teratas (tanpa batas).
#[derive(Clone, Debug, PartialEq, DeriveEntityModel, Serialize, Deserialize)]
#[sea_orm(table_name = "ref_tarif_ter")]
pub struct Model {
    #[sea_orm(primary_key)]
    pub id: i32,
    pub kategori: String,
    pub batas_bawah: i64,
    pub batas_atas: Option<i64>,
    pub tarif_persen: f64,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

impl ActiveModelBehavior for ActiveModel {}
