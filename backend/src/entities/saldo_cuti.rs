use sea_orm::entity::prelude::*;
use serde::{Deserialize, Serialize};

/// Saldo cuti per karyawan per jenis per tahun (migrasi 010).
/// Sisa TIDAK disimpan: sisa = kuota_awal + dibawa - terpakai.
#[derive(Clone, Debug, PartialEq, DeriveEntityModel, Serialize, Deserialize)]
#[sea_orm(table_name = "saldo_cuti")]
pub struct Model {
    #[sea_orm(primary_key)]
    pub id: i32,
    pub karyawan_id: i32,
    pub jenis_cuti_id: i32,
    pub tahun: i32,
    pub kuota_awal: f64,
    pub dibawa: f64,
    pub terpakai: f64,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

impl ActiveModelBehavior for ActiveModel {}
