use sea_orm::entity::prelude::*;
use serde::{Deserialize, Serialize};

/// Perintah lembur / SPL digital (migrasi 024): perintah tertulis
/// dari Admin HR, Manajer, atau atasan langsung untuk satu karyawan
/// pada satu tanggal, dengan jam rencana. Status AKTIF ->
/// TERPAKAI (pengajuan tertaut mencapai status akhir) atau
/// DIBATALKAN. Perintah tidak dihapus agar riwayatnya dapat
/// diaudit; dibuat_oleh_nama adalah snapshot teks nama pembuat.
#[derive(Clone, Debug, PartialEq, DeriveEntityModel, Serialize, Deserialize)]
#[sea_orm(table_name = "perintah_lembur")]
pub struct Model {
    #[sea_orm(primary_key)]
    pub id: i32,
    pub karyawan_id: i32,
    pub tanggal: String,
    pub jam_mulai_rencana: String,
    pub jam_selesai_rencana: String,
    pub tugas: String,
    pub dibuat_oleh_id: Option<i32>,
    pub dibuat_oleh_nama: Option<String>,
    pub status: String,
    pub dibuat_pada: String,
    pub diubah_pada: String,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

impl ActiveModelBehavior for ActiveModel {}
