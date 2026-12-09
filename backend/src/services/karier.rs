use crate::entities::{riwayat_karier, surat_peringatan};
use crate::models::{KarierResponse, SpResponse};

/// Pembentuk respons riwayat karier & surat peringatan (migrasi
/// 015). CRUD-nya di handler + Repository; di sini hanya logika
/// tampil yang dipakai banyak tempat (panel karyawan & dashboard).

pub fn karier_response(m: &riwayat_karier::Model, karyawan_nama: &str) -> KarierResponse {
    KarierResponse {
        id: m.id, karyawan_id: m.karyawan_id, karyawan_nama: karyawan_nama.to_string(),
        tanggal_efektif: m.tanggal_efektif.clone(), jenis: m.jenis.clone(),
        dari: m.dari_snapshot.clone(), ke: m.ke_snapshot.clone(),
        keterangan: m.keterangan.clone(), dibuat_pada: m.dibuat_pada.clone(),
    }
}

/// Status tampil SP: status tersimpan DICABUT/DIARSIPKAN apa
/// adanya; AKTIF menjadi BERLAKU bila hari ini <= berlaku_sampai,
/// selain itu BERAKHIR.
pub fn status_tampil_sp(m: &surat_peringatan::Model, hari_ini: &str) -> String {
    if m.status != "AKTIF" { return m.status.clone(); }
    if hari_ini <= m.berlaku_sampai.as_str() { "BERLAKU".to_string() } else { "BERAKHIR".to_string() }
}

pub fn sp_response(m: &surat_peringatan::Model, karyawan_nama: &str, hari_ini: &str) -> SpResponse {
    SpResponse {
        id: m.id, karyawan_id: m.karyawan_id, karyawan_nama: karyawan_nama.to_string(),
        tingkat: m.tingkat.clone(), tanggal: m.tanggal.clone(), alasan: m.alasan.clone(),
        berlaku_sampai: m.berlaku_sampai.clone(), status: m.status.clone(),
        status_tampil: status_tampil_sp(m, hari_ini), dibuat_pada: m.dibuat_pada.clone(),
    }
}
