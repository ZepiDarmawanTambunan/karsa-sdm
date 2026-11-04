use sea_orm::entity::prelude::*;
use serde::{Deserialize, Serialize};

/// Pola jam kerja (migrasi 004). Dua tipe:
/// - "TETAP" (fixed working hours): pola bawaan perusahaan, punya
///   hari_kerja ("1,2,3,4,5" = Senin..Jumat, ISO weekday).
/// - "SHIFT" (shift working hours): pola bergilir yang dipasang ke
///   karyawan lewat roster per tanggal; boleh lintas_hari (shift
///   malam yang menyeberang tengah malam).
/// Pola yang sudah punya roster/riwayat TIDAK dihapus — dinonaktifkan
/// (kolom aktif), mengikuti prinsip user.
#[derive(Clone, Debug, PartialEq, DeriveEntityModel, Serialize, Deserialize)]
#[sea_orm(table_name = "jam_kerja")]
pub struct Model {
    #[sea_orm(primary_key)]
    pub id: i32,
    pub nama: String,
    pub tipe: String,
    pub jam_masuk: String,
    pub jam_keluar: String,
    pub lintas_hari: bool,
    pub toleransi_menit: i32,
    pub hari_kerja: Option<String>,
    pub aktif: bool,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

impl ActiveModelBehavior for ActiveModel {}
