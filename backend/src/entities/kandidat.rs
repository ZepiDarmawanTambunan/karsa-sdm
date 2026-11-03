use sea_orm::entity::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, DeriveEntityModel, Serialize, Deserialize)]
#[sea_orm(table_name = "kandidat")]
pub struct Model {
    #[sea_orm(primary_key)]
    pub id: i32,
    pub nama: String,
    pub email: String,
    pub telepon: String,
    pub lowongan_id: i32,
    pub tahap: String,
    pub waktu_wawancara: Option<String>,
    // Snapshot judul (posisi) lowongan saat kandidat melamar (migrasi 002).
    pub posisi_snapshot: Option<String>,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

impl ActiveModelBehavior for ActiveModel {}
