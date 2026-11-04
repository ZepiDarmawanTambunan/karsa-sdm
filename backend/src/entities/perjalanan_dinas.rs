use sea_orm::entity::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, DeriveEntityModel, Serialize, Deserialize)]
#[sea_orm(table_name = "perjalanan_dinas")]
pub struct Model {
    #[sea_orm(primary_key)]
    pub id: i32,
    pub karyawan_id: i32,
    pub tujuan: String,
    pub keperluan: String,
    pub tanggal_berangkat: String,
    pub tanggal_kembali: String,
    pub biaya_transport: i64,
    pub biaya_penginapan: i64,
    pub uang_harian: i64,
    /// Dihitung server saat dibuat: transport + penginapan +
    /// uang_harian x jumlah hari inklusif.
    pub total_biaya: i64,
    pub status: String,
    // Snapshot nama/divisi/jabatan karyawan saat pengajuan dibuat
    // (migrasi 006, prinsip yang sama dengan snapshot migrasi 002).
    pub nama_snapshot: Option<String>,
    pub divisi_snapshot: Option<String>,
    pub jabatan_snapshot: Option<String>,
    pub dibuat_pada: String,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

impl ActiveModelBehavior for ActiveModel {}
