use sea_orm::entity::prelude::*;
use serde::{Deserialize, Serialize};

/// Alasan PHK + pengali pesangon/UPMK (ringkasan PP 35/2021
/// Pasal 41-56) sebagai DATA referensi (migrasi 020).
#[derive(Clone, Debug, PartialEq, DeriveEntityModel, Serialize, Deserialize)]
#[sea_orm(table_name = "alasan_phk")]
pub struct Model {
    #[sea_orm(primary_key)]
    pub id: i32,
    pub kode: String,
    pub nama: String,
    pub pengali_pesangon: f64,
    pub pengali_upmk: f64,
    pub keterangan: Option<String>,
    pub aktif: bool,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

impl ActiveModelBehavior for ActiveModel {}
