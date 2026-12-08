use sea_orm::entity::prelude::*;
use serde::{Deserialize, Serialize};

/// Satu BARIS VERSI parameter (migrasi 007). Perubahan parameter
/// membuat baris baru; baris lama tidak pernah ditimpa/dihapus.
#[derive(Clone, Debug, PartialEq, DeriveEntityModel, Serialize, Deserialize)]
#[sea_orm(table_name = "parameter_sistem")]
pub struct Model {
    #[sea_orm(primary_key)]
    pub id: i32,
    pub kunci: String,
    pub nilai: String,
    pub satuan: String,
    pub kelompok: String,
    pub label: String,
    /// REGULASI (ditetapkan peraturan) atau KEBIJAKAN (pilihan perusahaan).
    pub jenis: String,
    pub nilai_regulasi: Option<String>,
    pub sumber_regulasi: Option<String>,
    pub min_sah: Option<f64>,
    pub maks_sah: Option<f64>,
    pub berlaku_mulai: String,
    pub alasan: Option<String>,
    pub aktif: bool,
    pub diubah_oleh_id: Option<i32>,
    pub diubah_oleh_nama: Option<String>,
    pub dibuat_pada: String,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

impl ActiveModelBehavior for ActiveModel {}
