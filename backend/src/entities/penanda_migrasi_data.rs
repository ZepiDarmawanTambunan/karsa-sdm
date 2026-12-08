use sea_orm::entity::prelude::*;
use serde::{Deserialize, Serialize};

/// Penanda langkah migrasi DATA satu-kali (migrasi 012) — mencegah
/// langkah penyesuaian data lama berjalan berulang pada start
/// berikutnya (mis. pemetaan status berjenjang).
#[derive(Clone, Debug, PartialEq, DeriveEntityModel, Serialize, Deserialize)]
#[sea_orm(table_name = "penanda_migrasi_data")]
pub struct Model {
    #[sea_orm(primary_key, auto_increment = false)]
    pub kunci: String,
    pub dijalankan_pada: String,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

impl ActiveModelBehavior for ActiveModel {}
