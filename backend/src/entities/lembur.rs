use sea_orm::entity::prelude::*;
use serde::{Deserialize, Serialize};

/// Pengajuan lembur (migrasi 009). Jam & upah adalah SNAPSHOT hasil
/// hitung server; status mengikuti alur persetujuan berjenjang.
#[derive(Clone, Debug, PartialEq, DeriveEntityModel, Serialize, Deserialize)]
#[sea_orm(table_name = "lembur")]
pub struct Model {
    #[sea_orm(primary_key)]
    pub id: i32,
    pub karyawan_id: i32,
    pub tanggal: String,
    pub jam_mulai: String,
    pub jam_selesai: String,
    /// HARI_KERJA atau HARI_LIBUR.
    pub jenis: String,
    pub alasan: String,
    pub status: String,
    pub total_jam: f64,
    pub upah_sejam_snapshot: i64,
    pub dasar_upah_snapshot: i64,
    pub total_upah: i64,
    /// Pola hari libur yang dipakai: 5_HARI atau 6_HARI.
    pub pola_snapshot: Option<String>,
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
