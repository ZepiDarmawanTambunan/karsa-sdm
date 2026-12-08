use sea_orm::entity::prelude::*;
use serde::{Deserialize, Serialize};

/// Definisi komponen gaji sebagai DATA (migrasi 008): perusahaan
/// menambah/menonaktifkan komponen tanpa mengubah kode. Komponen
/// tidak dihapus — dinonaktifkan (aktif = false).
#[derive(Clone, Debug, PartialEq, DeriveEntityModel, Serialize, Deserialize)]
#[sea_orm(table_name = "komponen_gaji")]
pub struct Model {
    #[sea_orm(primary_key)]
    pub id: i32,
    pub nama: String,
    /// PENGHASILAN atau POTONGAN.
    pub jenis: String,
    /// NOMINAL, PERSEN_POKOK, PERSEN_BRUTO, MANUAL, atau OTOMATIS.
    pub basis: String,
    pub nilai_persen: Option<f64>,
    pub nilai_nominal: Option<i64>,
    pub kena_pajak: bool,
    pub masuk_dasar_bpjs: bool,
    pub tetap: bool,
    pub aktif: bool,
    pub dibuat_pada: String,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

impl ActiveModelBehavior for ActiveModel {}
