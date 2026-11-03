use sea_orm::entity::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, DeriveEntityModel, Serialize, Deserialize)]
#[sea_orm(table_name = "cuti")]
pub struct Model {
    #[sea_orm(primary_key)]
    pub id: i32,
    pub karyawan_id: i32,
    pub jenis: String,
    pub tanggal_mulai: String,
    pub tanggal_selesai: String,
    pub alasan: String,
    pub status: String,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

impl ActiveModelBehavior for ActiveModel {}
