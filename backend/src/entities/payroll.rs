use sea_orm::entity::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, DeriveEntityModel, Serialize, Deserialize)]
#[sea_orm(table_name = "payroll")]
pub struct Model {
    #[sea_orm(primary_key)]
    pub id: i32,
    pub karyawan_id: i32,
    pub periode: String,
    pub gaji_pokok: i64,
    pub tunjangan: i64,
    pub bpjs_kesehatan: i64,
    pub bpjs_ketenagakerjaan: i64,
    pub pph21: i64,
    pub gaji_bersih: i64,
    pub status: String,
    // Snapshot master saat payroll dibuat (migrasi 002) — riwayat tidak
    // berubah walau data master karyawan berubah sesudahnya.
    pub nama_snapshot: Option<String>,
    pub divisi_snapshot: Option<String>,
    pub jabatan_snapshot: Option<String>,
    // Kolom payroll resmi (migrasi 008): bruto pajak & total beban
    // perusahaan + snapshot konteks perhitungan (PTKP, kategori &
    // tarif TER, versi parameter) agar slip lama tidak berubah.
    pub bruto_pajak: i64,
    pub total_beban_perusahaan: i64,
    pub status_ptkp_snapshot: Option<String>,
    pub kategori_ter_snapshot: Option<String>,
    pub tarif_ter_snapshot: Option<f64>,
    pub bulan_terakhir: bool,
    pub versi_parameter_snapshot: Option<String>,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

impl ActiveModelBehavior for ActiveModel {}
