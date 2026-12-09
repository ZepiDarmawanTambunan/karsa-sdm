use sea_orm::entity::prelude::*;
use serde::{Deserialize, Serialize};

/// Riwayat karier karyawan (migrasi 015): mutasi/promosi/demosi/
/// perubahan jabatan/gaji. Nilai dari/ke disimpan sebagai SNAPSHOT
/// TEKS — bukan relasi hidup — agar riwayat tidak ikut berubah
/// saat data master karyawan berubah.
#[derive(Clone, Debug, PartialEq, DeriveEntityModel, Serialize, Deserialize)]
#[sea_orm(table_name = "riwayat_karier")]
pub struct Model {
    #[sea_orm(primary_key)]
    pub id: i32,
    pub karyawan_id: i32,
    pub tanggal_efektif: String,
    /// MUTASI/PROMOSI/DEMOSI/PERUBAHAN_JABATAN/PERUBAHAN_GAJI/LAINNYA.
    pub jenis: String,
    pub dari_snapshot: Option<String>,
    pub ke_snapshot: Option<String>,
    pub keterangan: Option<String>,
    pub dibuat_pada: String,
    pub diubah_pada: String,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

impl ActiveModelBehavior for ActiveModel {}
