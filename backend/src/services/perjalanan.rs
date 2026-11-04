//! Service PERJALANAN DINAS (migrasi 006): penghitungan biaya dan
//! sinkronisasi absensi berstatus "Dinas".
//!
//! Aturan biaya: total = biaya_transport + biaya_penginapan +
//! uang_harian x jumlah hari INKLUSIF (berangkat s/d kembali).
//! Uang harian hanya tercatat di pengajuan ini — payroll TIDAK
//! diubah oleh fitur ini.
//!
//! Aturan absensi:
//! - Saat pengajuan DISETUJUI, untuk setiap tanggal dalam rentang
//!   yang BELUM punya baris absensi dibuat baris berstatus "Dinas"
//!   dengan keterangan penanda "Perjalanan dinas #<id>" dan snapshot
//!   nama/divisi dari pengajuan. Baris yang sudah ada (check-in,
//!   seed, dsb.) TIDAK pernah ditimpa.
//! - Saat status berubah dari Disetujui menjadi bukan Disetujui,
//!   baris "Dinas" otomatis milik pengajuan itu dibersihkan lewat
//!   penandanya — DENGAN satu pengecualian aman: tanggal yang masih
//!   dicakup perjalanan LAIN yang Disetujui untuk karyawan yang
//!   sama barisnya DIPERTAHANKAN dan penandanya dialihkan ke
//!   perjalanan penutup itu (jadi pembersihan perjalanan penutup
//!   nantinya tetap menemukannya). Baris buatan manusia tidak
//!   pernah tersentuh. Menyetujui kembali akan membuat ulang baris
//!   yang hilang, jadi kedua arah idempotent.
use crate::entities::perjalanan_dinas::Model as Perjalanan;
use crate::error::AppResult;
use crate::repositories::{AbsensiRepository, KaryawanRepository, PerjalananRepository};
use chrono::{Duration, NaiveDate};
use sea_orm::DatabaseConnection;

/// Jumlah hari inklusif antara dua tanggal ISO; 0 bila tak terparse.
pub fn jumlah_hari(berangkat: &str, kembali: &str) -> i64 {
    let (Ok(b), Ok(k)) = (
        NaiveDate::parse_from_str(berangkat, "%Y-%m-%d"),
        NaiveDate::parse_from_str(kembali, "%Y-%m-%d"),
    ) else {
        return 0;
    };
    let n = (k - b).num_days() + 1;
    if n < 0 { 0 } else { n }
}

/// Total biaya perjalanan, dihitung dengan aritmetika i128 lalu
/// dijepit ke rentang i64 agar input ekstrem tidak pernah overflow.
pub fn hitung_total(biaya_transport: i64, biaya_penginapan: i64, uang_harian: i64, hari: i64) -> i64 {
    let total = biaya_transport as i128 + biaya_penginapan as i128 + uang_harian as i128 * hari.max(0) as i128;
    total.clamp(0, i64::MAX as i128) as i64
}

/// Penanda unik per pengajuan pada keterangan baris absensi
/// otomatis — kunci identifikasi yang aman untuk pembersihan.
pub fn penanda_absensi(perjalanan_id: i32) -> String {
    format!("Perjalanan dinas #{perjalanan_id}")
}

/// Buat baris absensi "Dinas" untuk tanggal-tanggal dalam rentang
/// perjalanan yang belum mempunyai baris absensi apa pun.
pub async fn sinkronkan_absensi_dinas(db: &DatabaseConnection, p: &Perjalanan) -> AppResult<()> {
    let absensi = AbsensiRepository::new(db.clone());
    let (Ok(mut d), Ok(kembali)) = (
        NaiveDate::parse_from_str(&p.tanggal_berangkat, "%Y-%m-%d"),
        NaiveDate::parse_from_str(&p.tanggal_kembali, "%Y-%m-%d"),
    ) else {
        return Ok(());
    };
    // Snapshot nama/divisi dari pengajuan; fallback master karyawan
    // hanya untuk baris lama tanpa snapshot.
    let mut nama = p.nama_snapshot.clone().unwrap_or_default();
    let mut divisi = p.divisi_snapshot.clone().unwrap_or_default();
    if nama.is_empty() || divisi.is_empty() {
        if let Some(k) = KaryawanRepository::new(db.clone()).find_by_id(p.karyawan_id).await? {
            if nama.is_empty() { nama = k.nama; }
            if divisi.is_empty() { divisi = k.divisi; }
        }
    }
    let penanda = penanda_absensi(p.id);
    while d <= kembali {
        let ds = d.format("%Y-%m-%d").to_string();
        if absensi.find_by_karyawan_tanggal(p.karyawan_id, &ds).await?.is_none() {
            absensi.create_berjadwal(
                p.karyawan_id, &ds, None, None, "Dinas", 0.0, &nama, &divisi, None, Some(&penanda),
            ).await?;
        }
        d += Duration::days(1);
    }
    Ok(())
}

/// Bersihkan baris absensi "Dinas" otomatis milik pengajuan ini:
/// per baris penanda pengajuan ini — bila tanggalnya masih dicakup
/// perjalanan lain yang DISETUJUI untuk karyawan yang sama, baris
/// DIPERTAHANKAN dan penandanya dialihkan ke perjalanan penutup
/// itu; selain itu baris dihapus. (Perbandingan tanggal string ISO
/// YYYY-MM-DD setara perbandingan kronologis.)
/// Mengembalikan jumlah baris yang benar-benar dihapus.
pub async fn bersihkan_absensi_dinas(db: &DatabaseConnection, p: &Perjalanan) -> AppResult<u64> {
    let absensi = AbsensiRepository::new(db.clone());
    let rows = absensi.list_dinas_otomatis(p.karyawan_id, &penanda_absensi(p.id)).await?;
    if rows.is_empty() { return Ok(0); }
    let lain = PerjalananRepository::new(db.clone())
        .list_disetujui_karyawan(p.karyawan_id, p.id).await?;
    let mut dihapus = 0u64;
    for r in rows {
        let penutup = lain.iter().find(|l| {
            l.tanggal_berangkat.as_str() <= r.tanggal.as_str()
                && r.tanggal.as_str() <= l.tanggal_kembali.as_str()
        });
        match penutup {
            Some(l) => { absensi.ubah_keterangan(r.id, &penanda_absensi(l.id)).await?; }
            None => { dihapus += absensi.hapus_by_id(r.id).await?; }
        }
    }
    Ok(dihapus)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn jumlah_hari_inklusif() {
        assert_eq!(jumlah_hari("2027-05-10", "2027-05-10"), 1);
        assert_eq!(jumlah_hari("2027-05-10", "2027-05-12"), 3);
        assert_eq!(jumlah_hari("2027-05-12", "2027-05-10"), 0);
        assert_eq!(jumlah_hari("bukan", "tanggal"), 0);
    }

    #[test]
    fn total_biaya_sesuai_rumus() {
        // 500rb transport + 900rb penginapan + 200rb x 3 hari = 2jt.
        assert_eq!(hitung_total(500_000, 900_000, 200_000, 3), 2_000_000);
        assert_eq!(hitung_total(0, 0, 0, 5), 0);
        assert_eq!(hitung_total(750_000, 0, 150_000, 1), 900_000);
        // Input ekstrem tidak overflow / tidak panik.
        assert_eq!(hitung_total(i64::MAX, i64::MAX, i64::MAX, 365), i64::MAX);
    }

    #[test]
    fn penanda_unik_per_pengajuan() {
        assert_eq!(penanda_absensi(7), "Perjalanan dinas #7");
        assert_ne!(penanda_absensi(7), penanda_absensi(8));
    }
}
