use sea_orm::entity::prelude::*;
use serde::{Deserialize, Serialize};

/// Roster/jadwal (migrasi 004): pasangan karyawan+tanggal dipasangi
/// satu pola SHIFT. Unik per (karyawan_id, tanggal) — memasang ulang
/// pada pasangan yang sama MENGGANTI shift-nya (upsert).
/// Roster adalah jadwal KE DEPAN (bukan riwayat), jadi boleh diubah
/// dan dihapus; yang sudah menjadi riwayat adalah baris absensi
/// beserta snapshot jadwalnya.
#[derive(Clone, Debug, PartialEq, DeriveEntityModel, Serialize, Deserialize)]
#[sea_orm(table_name = "roster")]
pub struct Model {
    #[sea_orm(primary_key)]
    pub id: i32,
    pub karyawan_id: i32,
    pub tanggal: String,
    pub jam_kerja_id: i32,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

impl ActiveModelBehavior for ActiveModel {}
