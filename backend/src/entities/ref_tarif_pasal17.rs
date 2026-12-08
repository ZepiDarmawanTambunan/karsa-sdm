use sea_orm::entity::prelude::*;
use serde::{Deserialize, Serialize};

/// Lapisan tarif Pasal 17 ayat (1) huruf a UU PPh (DATA).
/// batas_atas NULL = lapisan teratas (tanpa batas).
#[derive(Clone, Debug, PartialEq, DeriveEntityModel, Serialize, Deserialize)]
#[sea_orm(table_name = "ref_tarif_pasal17")]
pub struct Model {
    #[sea_orm(primary_key)]
    pub id: i32,
    pub batas_bawah: i64,
    pub batas_atas: Option<i64>,
    pub tarif_persen: f64,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

impl ActiveModelBehavior for ActiveModel {}
