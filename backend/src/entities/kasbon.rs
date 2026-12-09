use sea_orm::entity::prelude::*;
use serde::{Deserialize, Serialize};

/// Kasbon / pinjaman karyawan (migrasi 016). Sisa TIDAK disimpan:
/// dihitung nominal - total kasbon_pembayaran. Status:
/// AKTIF/LUNAS/DIBATALKAN. Kasbon tidak dihapus.
#[derive(Clone, Debug, PartialEq, DeriveEntityModel, Serialize, Deserialize)]
#[sea_orm(table_name = "kasbon")]
pub struct Model {
    #[sea_orm(primary_key)]
    pub id: i32,
    pub karyawan_id: i32,
    pub tanggal: String,
    pub nominal: i64,
    pub cicilan_per_bulan: i64,
    pub status: String,
    pub keterangan: Option<String>,
    pub nama_snapshot: Option<String>,
    pub divisi_snapshot: Option<String>,
    pub dibuat_pada: String,
    pub diubah_pada: String,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

impl ActiveModelBehavior for ActiveModel {}
