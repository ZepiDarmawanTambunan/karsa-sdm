//! KONTRAK KERJA (migrasi 011, Rancangan Bab 6) — perhitungan
//! MURNI masa kerja & kompensasi PKWT:
//! kompensasi = (masa kerja dalam bulan / pembagi parameter,
//! bawaan 12) x upah sebulan (UU 13/2003 jo. PP 35/2021 Pasal 15).
//! Contoh dokumen: masa kerja 6 bulan, upah 6.000.000 ->
//! kompensasi 3.000.000.
use chrono::{Datelike, NaiveDate};

/// Masa kerja dalam bulan (pecahan) antara dua tanggal: bulan
/// kalender penuh + sisa hari / 30. Akhir sebelum mulai -> 0.
pub fn masa_kerja_bulan(mulai: &str, akhir: &str) -> f64 {
    let (Ok(m), Ok(a)) = (
        NaiveDate::parse_from_str(mulai, "%Y-%m-%d"),
        NaiveDate::parse_from_str(akhir, "%Y-%m-%d"),
    ) else { return 0.0 };
    if a < m { return 0.0; }
    let bulan_penuh = (a.year() - m.year()) * 12 + (a.month() as i32 - m.month() as i32)
        - if a.day() < m.day() { 1 } else { 0 };
    // Sisa hari setelah bulan penuh terakhir.
    let jangkar = tambah_bulan(m, bulan_penuh);
    let sisa_hari = (a - jangkar).num_days() as f64;
    bulan_penuh as f64 + sisa_hari / 30.0
}

fn tambah_bulan(d: NaiveDate, bulan: i32) -> NaiveDate {
    let total = (d.year() * 12 + d.month() as i32 - 1) + bulan;
    let tahun = total.div_euclid(12);
    let bln = (total.rem_euclid(12) + 1) as u32;
    let hari = d.day().min(hari_dalam_bulan(tahun, bln));
    NaiveDate::from_ymd_opt(tahun, bln, hari).unwrap_or(d)
}

fn hari_dalam_bulan(tahun: i32, bulan: u32) -> u32 {
    let (ty, tm) = if bulan == 12 { (tahun + 1, 1) } else { (tahun, bulan + 1) };
    let pertama = NaiveDate::from_ymd_opt(tahun, bulan, 1).unwrap();
    let berikut = NaiveDate::from_ymd_opt(ty, tm, 1).unwrap();
    (berikut - pertama).num_days() as u32
}

/// Kompensasi PKWT dari masa kerja & upah sebulan (snapshot).
pub fn hitung_kompensasi(masa_kerja_bulan: f64, upah_sebulan: i64, pembagi: f64) -> i64 {
    if pembagi <= 0.0 { return 0; }
    (masa_kerja_bulan / pembagi * upah_sebulan as f64).round() as i64
}

/// Sisa hari menuju tanggal selesai (negatif = sudah lewat).
/// None bila tanggal tak terparse / tidak ada tanggal selesai.
pub fn sisa_hari(tanggal_selesai: &Option<String>, hari_ini: &str) -> Option<i64> {
    let s = tanggal_selesai.as_ref()?;
    let (Ok(a), Ok(b)) = (
        NaiveDate::parse_from_str(s, "%Y-%m-%d"),
        NaiveDate::parse_from_str(hari_ini, "%Y-%m-%d"),
    ) else { return None };
    Some((a - b).num_days())
}

/// Rakit respons kontrak dari baris + konteks: estimasi kompensasi
/// dihitung LIVE dengan rumus yang sama seperti saat kontrak
/// berakhir (untuk baris Berakhir, nilai snapshot yang tersimpan
/// yang ditampilkan sebagai kompensasi final).
pub fn respons(
    k: &crate::entities::kontrak::Model,
    karyawan_nama: String,
    divisi: String,
    jabatan: String,
    hari_ini: &str,
    pembagi: f64,
) -> crate::models::KontrakResponse {
    let acuan_akhir = k.tanggal_selesai.clone().unwrap_or_else(|| hari_ini.to_string());
    let masa = masa_kerja_bulan(&k.tanggal_mulai, &acuan_akhir);
    let estimasi = if k.jenis == "PKWT" {
        hitung_kompensasi(masa, k.gaji_pokok_snapshot, pembagi)
    } else { 0 };
    crate::models::KontrakResponse {
        id: k.id, karyawan_id: k.karyawan_id,
        karyawan_nama, divisi, jabatan,
        jenis: k.jenis.clone(), nomor_kontrak: k.nomor_kontrak.clone(),
        tanggal_mulai: k.tanggal_mulai.clone(), tanggal_selesai: k.tanggal_selesai.clone(),
        masa_percobaan_bulan: k.masa_percobaan_bulan, gaji_pokok: k.gaji_pokok_snapshot,
        status: k.status.clone(), kontrak_sebelumnya_id: k.kontrak_sebelumnya_id,
        kompensasi: k.kompensasi_snapshot,
        estimasi_kompensasi: k.kompensasi_snapshot.unwrap_or(estimasi),
        sisa_hari: sisa_hari(&k.tanggal_selesai, hari_ini),
        catatan: k.catatan.clone(), dibuat_pada: k.dibuat_pada.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn contoh_dokumen_6_bulan_upah_6jt() {
        let masa = masa_kerja_bulan("2025-01-01", "2025-07-01");
        assert_eq!(masa, 6.0);
        assert_eq!(hitung_kompensasi(masa, 6_000_000, 12.0), 3_000_000);
    }

    #[test]
    fn masa_kerja_12_bulan_penuh() {
        assert_eq!(masa_kerja_bulan("2025-01-15", "2026-01-15"), 12.0);
        assert_eq!(hitung_kompensasi(12.0, 6_000_000, 12.0), 6_000_000);
        assert_eq!(masa_kerja_bulan("2026-01-15", "2025-01-15"), 0.0);
    }

    #[test]
    fn sisa_hari_dan_jangkar_bulan() {
        assert_eq!(sisa_hari(&Some("2026-12-10".into()), "2026-12-01"), Some(9));
        assert_eq!(sisa_hari(&Some("2026-11-28".into()), "2026-12-01"), Some(-3));
        assert_eq!(sisa_hari(&None, "2026-12-01"), None);
    }
}
