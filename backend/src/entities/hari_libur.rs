use sea_orm::entity::prelude::*;
use serde::{Deserialize, Serialize};

/// Hari libur (migrasi 010): NASIONAL, CUTI_BERSAMA, atau KHUSUS
/// (perusahaan). Data awal 2026 dari SKB 3 Menteri diisi seed dan
/// dapat diubah Admin HR/Manajer. Hari libur dinonaktifkan, bukan
/// dihapus, agar penentuan lembur masa lalu tetap dapat diaudit.
#[derive(Clone, Debug, PartialEq, DeriveEntityModel, Serialize, Deserialize)]
#[sea_orm(table_name = "hari_libur")]
pub struct Model {
    #[sea_orm(primary_key)]
    pub id: i32,
    pub tanggal: String,
    pub nama: String,
    pub jenis: String,
    pub sumber: Option<String>,
    pub aktif: bool,
    /// Migrasi 024: perusahaan menetapkan hari libur ini sebagai
    /// hari lembur yang berlaku (true, bawaan) atau tidak (false —
    /// pengajuan lembur pada tanggal ini ditolak di semua mode).
    pub lembur_berlaku: bool,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

impl ActiveModelBehavior for ActiveModel {}
