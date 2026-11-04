use sea_orm::entity::prelude::*;
use serde::{Deserialize, Serialize};

/// Dokumen/berkas terunggah (migrasi 005). Pemiliknya polimorfik
/// ringan: pemilik_tipe ∈ KARYAWAN | KANDIDAT | CUTI + pemilik_id.
/// Berkas fisik disimpan di folder uploads dengan nama_simpan acak
/// (UUID + ekstensi dari magic bytes); nama_asli hanya untuk tampil
/// & unduh. Dokumen berelasi TIDAK dihapus — diarsipkan (aktif=false)
/// dan dapat dipulihkan; pengunggah_snapshot membekukan nama
/// pengunggah saat unggah (prinsip snapshot).
#[derive(Clone, Debug, PartialEq, DeriveEntityModel, Serialize, Deserialize)]
#[sea_orm(table_name = "dokumen")]
pub struct Model {
    #[sea_orm(primary_key)]
    pub id: i32,
    pub pemilik_tipe: String,
    pub pemilik_id: i32,
    pub kategori: String,
    pub nama_asli: String,
    pub nama_simpan: String,
    pub mime: String,
    pub ukuran: i64,
    pub diupload_oleh_id: i32,
    pub pengunggah_snapshot: String,
    pub aktif: bool,
    pub dibuat_pada: String,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

impl ActiveModelBehavior for ActiveModel {}
