use sea_orm::entity::prelude::*;
use serde::{Deserialize, Serialize};

/// Master jenis cuti sebagai DATA (migrasi 010) — bukan enum
/// hardcode. kuota_hari NULL berarti tanpa kuota tahunan.
/// pengurang_kuota_tahunan: jenis khusus (mis. menikah, keluarga
/// meninggal) yang menurut PP 35/2021 Pasal 40 ayat (4) boleh
/// mengurangi kuota cuti tahunan bila kuotanya sendiri habis —
/// dicatat sebagai penanda kebijakan; pengecekan saldo aplikasi
/// memakai kuota jenis itu sendiri.
#[derive(Clone, Debug, PartialEq, DeriveEntityModel, Serialize, Deserialize)]
#[sea_orm(table_name = "jenis_cuti")]
pub struct Model {
    #[sea_orm(primary_key)]
    pub id: i32,
    pub kode: String,
    pub nama: String,
    pub kuota_hari: Option<f64>,
    /// HARI atau BULAN.
    pub satuan_kuota: String,
    pub berbayar: bool,
    pub butuh_lampiran: bool,
    pub kategori_lampiran: Option<String>,
    /// "P" (perempuan), "L" (laki-laki), atau NULL (semua).
    pub khusus_gender: Option<String>,
    pub pengurang_kuota_tahunan: bool,
    pub aktif: bool,
    pub urutan: i32,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

impl ActiveModelBehavior for ActiveModel {}
