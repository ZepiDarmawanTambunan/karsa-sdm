use sea_orm::entity::prelude::*;
use serde::{Deserialize, Serialize};

/// Pelatihan & sertifikasi karyawan (migrasi 021). Status
/// sertifikat dihitung dari berlaku_sampai (tidak disimpan).
#[derive(Clone, Debug, PartialEq, DeriveEntityModel, Serialize, Deserialize)]
#[sea_orm(table_name = "pelatihan")]
pub struct Model {
    #[sea_orm(primary_key)]
    pub id: i32,
    pub karyawan_id: i32,
    pub nama_pelatihan: String,
    pub penyelenggara: String,
    pub tanggal_mulai: String,
    pub tanggal_selesai: String,
    pub nomor_sertifikat: Option<String>,
    pub berlaku_sampai: Option<String>,
    pub keterangan: Option<String>,
    pub dibuat_pada: String,
    pub diubah_pada: String,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

impl ActiveModelBehavior for ActiveModel {}
