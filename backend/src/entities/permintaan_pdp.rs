use sea_orm::entity::prelude::*;
use serde::{Deserialize, Serialize};

/// Permintaan hak subjek data UU PDP (migrasi 022). Mencatat
/// PROSES penanganan; status SELESAI tidak menghapus data inti
/// (tindak lanjut penonaktifan/anonimisasi manual di luar sistem).
#[derive(Clone, Debug, PartialEq, DeriveEntityModel, Serialize, Deserialize)]
#[sea_orm(table_name = "permintaan_pdp")]
pub struct Model {
    #[sea_orm(primary_key)]
    pub id: i32,
    pub karyawan_id: Option<i32>,
    pub subjek_nama: String,
    pub jenis: String,
    pub tanggal: String,
    pub keterangan: Option<String>,
    pub status: String,
    pub ditangani_oleh: Option<String>,
    pub tanggal_selesai: Option<String>,
    pub dibuat_pada: String,
    pub diubah_pada: String,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

impl ActiveModelBehavior for ActiveModel {}
