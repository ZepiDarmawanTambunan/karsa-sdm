use sea_orm::entity::prelude::*;
use serde::{Deserialize, Serialize};

/// Kontrak kerja (migrasi 011). Gaji/jabatan/divisi/nama adalah
/// SNAPSHOT saat kontrak dibuat. Perpanjangan membuat baris baru
/// tertaut lewat kontrak_sebelumnya_id; baris lama tidak dihapus.
#[derive(Clone, Debug, PartialEq, DeriveEntityModel, Serialize, Deserialize)]
#[sea_orm(table_name = "kontrak")]
pub struct Model {
    #[sea_orm(primary_key)]
    pub id: i32,
    pub karyawan_id: i32,
    /// PKWT atau PKWTT.
    pub jenis: String,
    pub nomor_kontrak: String,
    pub tanggal_mulai: String,
    pub tanggal_selesai: Option<String>,
    pub masa_percobaan_bulan: Option<i32>,
    pub gaji_pokok_snapshot: i64,
    pub jabatan_snapshot: Option<String>,
    pub divisi_snapshot: Option<String>,
    pub nama_snapshot: Option<String>,
    /// Berjalan, Berakhir, Diperpanjang, atau Dikonversi.
    pub status: String,
    pub kontrak_sebelumnya_id: Option<i32>,
    /// Hasil hitung kompensasi PKWT saat kontrak berakhir (snapshot).
    pub kompensasi_snapshot: Option<i64>,
    pub catatan: Option<String>,
    pub dibuat_pada: String,
    pub diubah_pada: String,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

impl ActiveModelBehavior for ActiveModel {}
