use sea_orm::entity::prelude::*;
use serde::{Deserialize, Serialize};

/// Referensi PTKP per status (DATA — PMK 101/2016 jo. PMK 168/2023).
#[derive(Clone, Debug, PartialEq, DeriveEntityModel, Serialize, Deserialize)]
#[sea_orm(table_name = "ref_ptkp")]
pub struct Model {
    #[sea_orm(primary_key, auto_increment = false)]
    pub status_ptkp: String,
    pub nilai_tahunan: i64,
    pub kategori_ter: String,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

impl ActiveModelBehavior for ActiveModel {}
