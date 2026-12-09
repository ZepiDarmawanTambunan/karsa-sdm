use sea_orm::entity::prelude::*;
use serde::{Deserialize, Serialize};

/// Jadwal pembayaran THR per tahun (migrasi 019). Status:
/// RENCANA / TERBAYAR. Penerima dibekukan sebagai snapshot di
/// thr_penerima saat jadwal dibuat / dihitung ulang.
#[derive(Clone, Debug, PartialEq, DeriveEntityModel, Serialize, Deserialize)]
#[sea_orm(table_name = "jadwal_thr")]
pub struct Model {
    #[sea_orm(primary_key)]
    pub id: i32,
    pub tahun: i32,
    pub tanggal_bayar: String,
    pub keterangan: Option<String>,
    pub status: String,
    pub dibuat_pada: String,
    pub diubah_pada: String,
    pub dibayar_pada: Option<String>,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

impl ActiveModelBehavior for ActiveModel {}
