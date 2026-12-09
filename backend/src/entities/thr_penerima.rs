use sea_orm::entity::prelude::*;
use serde::{Deserialize, Serialize};

/// Penerima THR dengan SNAPSHOT perhitungan (migrasi 019):
/// masa kerja, upah sebulan & nominal dibekukan saat jadwal
/// dibuat/dihitung ulang. payroll_id terisi saat THR masuk slip.
#[derive(Clone, Debug, PartialEq, DeriveEntityModel, Serialize, Deserialize)]
#[sea_orm(table_name = "thr_penerima")]
pub struct Model {
    #[sea_orm(primary_key)]
    pub id: i32,
    pub jadwal_id: i32,
    pub karyawan_id: i32,
    pub karyawan_nama: String,
    pub divisi: String,
    pub masa_kerja_bulan: i32,
    pub upah_sebulan: i64,
    pub nominal: i64,
    pub payroll_id: Option<i32>,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

impl ActiveModelBehavior for ActiveModel {}
