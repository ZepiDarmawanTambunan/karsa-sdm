use sea_orm::entity::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, DeriveEntityModel, Serialize, Deserialize)]
#[sea_orm(table_name = "cuti")]
pub struct Model {
    #[sea_orm(primary_key)]
    pub id: i32,
    pub karyawan_id: i32,
    pub jenis: String,
    pub tanggal_mulai: String,
    pub tanggal_selesai: String,
    pub alasan: String,
    pub status: String,
    // Snapshot nama/divisi karyawan saat pengajuan dibuat (migrasi 002).
    pub nama_snapshot: Option<String>,
    pub divisi_snapshot: Option<String>,
    // Master jenis cuti (migrasi 010): id referensi + jumlah hari
    // kerja terhitung saat pengajuan; kolom jenis di atas tetap teks
    // snapshot. saldo_dikonsumsi menandai saldo sudah ditambah ke
    // terpakai (idempotent — efek samping persetujuan final).
    pub jenis_cuti_id: Option<i32>,
    pub jumlah_hari: Option<f64>,
    pub saldo_dikonsumsi: bool,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

impl ActiveModelBehavior for ActiveModel {}
