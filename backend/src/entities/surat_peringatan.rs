use sea_orm::entity::prelude::*;
use serde::{Deserialize, Serialize};

/// Surat Peringatan SP1/SP2/SP3 (migrasi 015). Status tersimpan:
/// AKTIF/DICABUT/DIARSIPKAN (SP tidak dihapus). Apakah SP masih
/// BERLAKU dihitung saat dibaca: status AKTIF dan hari ini <=
/// berlaku_sampai.
#[derive(Clone, Debug, PartialEq, DeriveEntityModel, Serialize, Deserialize)]
#[sea_orm(table_name = "surat_peringatan")]
pub struct Model {
    #[sea_orm(primary_key)]
    pub id: i32,
    pub karyawan_id: i32,
    /// SP1, SP2, atau SP3.
    pub tingkat: String,
    pub tanggal: String,
    pub alasan: String,
    pub berlaku_sampai: String,
    pub status: String,
    pub dibuat_pada: String,
    pub diubah_pada: String,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

impl ActiveModelBehavior for ActiveModel {}
