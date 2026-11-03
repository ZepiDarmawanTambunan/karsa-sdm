use sea_orm::entity::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, DeriveEntityModel, Serialize, Deserialize)]
#[sea_orm(table_name = "absensi")]
pub struct Model {
    #[sea_orm(primary_key)]
    pub id: i32,
    pub karyawan_id: i32,
    pub tanggal: String,
    pub jam_masuk: Option<String>,
    pub jam_keluar: Option<String>,
    pub status: String,
    pub lembur_jam: f64,
    // Snapshot nama/divisi karyawan saat catatan dibuat (migrasi 002).
    pub nama_snapshot: Option<String>,
    pub divisi_snapshot: Option<String>,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

impl ActiveModelBehavior for ActiveModel {}
