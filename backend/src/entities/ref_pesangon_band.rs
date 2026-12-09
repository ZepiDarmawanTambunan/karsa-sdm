use sea_orm::entity::prelude::*;
use serde::{Deserialize, Serialize};

/// Pita masa kerja uang pesangon PP 35/2021 Pasal 40 ayat (2)
/// sebagai DATA referensi (migrasi 020). min_bulan inklusif,
/// max_bulan inklusif (NULL = tanpa batas atas).
#[derive(Clone, Debug, PartialEq, DeriveEntityModel, Serialize, Deserialize)]
#[sea_orm(table_name = "ref_pesangon_band")]
pub struct Model {
    #[sea_orm(primary_key)]
    pub id: i32,
    pub min_bulan: i32,
    pub max_bulan: Option<i32>,
    pub jumlah_bulan: i32,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

impl ActiveModelBehavior for ActiveModel {}
