use sea_orm::entity::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, DeriveEntityModel, Serialize, Deserialize)]
#[sea_orm(table_name = "absensi")]
pub struct Model {
    #[sea_orm(primary_key)]
    pub id: i32,
    pub karyawan_id: i32,
    pub tanggal: String,
    pub jam_masuk: Option<String>,
    pub jam_keluar: Option<String>,
    pub status: String,
    pub lembur_jam: f64,
    // Snapshot nama/divisi karyawan saat catatan dibuat (migrasi 002).
    pub nama_snapshot: Option<String>,
    pub divisi_snapshot: Option<String>,
    // Snapshot jadwal yang berlaku saat check-in (migrasi 004): nama
    // pola/shift + jam masuk/keluar jadwalnya. Perubahan pola/shift
    // sesudahnya tidak mengubah riwayat ini.
    pub jadwal_nama_snapshot: Option<String>,
    pub jadwal_masuk_snapshot: Option<String>,
    pub jadwal_keluar_snapshot: Option<String>,
    // Toleransi (menit) pola/shift saat check-in (migrasi 024),
    // disalin bersama snapshot jadwal agar rekap keterlambatan
    // historis tidak berubah saat pola diubah. NULL untuk baris
    // lama sebelum migrasi ini: rekap memakai toleransi 0.
    pub jadwal_toleransi_snapshot: Option<i32>,
    // Keterangan konteks, mis. "Di luar hari kerja (pola tetap)".
    pub keterangan: Option<String>,
    // Snapshot lokasi check-in (migrasi 013): koordinat perangkat,
    // jarak terhitung dari titik kantor, dan penanda
    // DALAM_RADIUS/LUAR_RADIUS/TANPA_LOKASI. Semua NULL bila fitur
    // lokasi tidak aktif (parameter kantor.* kosong).
    pub lokasi_lat: Option<f64>,
    pub lokasi_long: Option<f64>,
    pub jarak_meter: Option<f64>,
    pub penanda_lokasi: Option<String>,
    // Path relatif foto absensi ONLINE (migrasi 023): foto kamera
    // saat absen masuk & absen keluar lewat endpoint self-service.
    // NULL untuk baris lama/absensi manual, dan untuk absensi
    // online tanpa foto (parameter absensi.foto_wajib dimatikan).
    pub foto_masuk: Option<String>,
    pub foto_keluar: Option<String>,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

impl ActiveModelBehavior for ActiveModel {}
