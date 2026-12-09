use sea_orm::entity::prelude::*;
use serde::{Deserialize, Serialize};

/// Klaim reimbursement karyawan (migrasi 016). Status mengikuti
/// alur persetujuan berjenjang generik (MENUNGGU_ATASAN ->
/// MENUNGGU_HR -> Disetujui/Ditolak/Dibatalkan). Klaim Disetujui
/// masuk payroll periode bulan tanggalnya sebagai penghasilan
/// NON-kena-pajak, ditandai masuk_payroll + payroll_id.
#[derive(Clone, Debug, PartialEq, DeriveEntityModel, Serialize, Deserialize)]
#[sea_orm(table_name = "klaim")]
pub struct Model {
    #[sea_orm(primary_key)]
    pub id: i32,
    pub karyawan_id: i32,
    pub kategori_id: Option<i32>,
    pub kategori_snapshot: String,
    pub tanggal: String,
    pub nominal: i64,
    pub keterangan: Option<String>,
    pub status: String,
    pub masuk_payroll: bool,
    pub payroll_id: Option<i32>,
    pub nama_snapshot: Option<String>,
    pub divisi_snapshot: Option<String>,
    pub dibuat_pada: String,
    pub diubah_pada: String,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

impl ActiveModelBehavior for ActiveModel {}
