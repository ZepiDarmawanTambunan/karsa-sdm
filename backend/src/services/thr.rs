//! Service THR (Permenaker 6/2016): masa kerja, upah sebulan,
//! dan prorata. Upah sebulan = gaji pokok + tunjangan TETAP
//! (komponen PENGHASILAN ber-flag `tetap` dari penugasan aktif;
//! basis NOMINAL / PERSEN_POKOK / MANUAL bernilai). Komponen
//! PERSEN_BRUTO & tidak tetap tidak dihitung — ia bukan upah
//! tetap sebulan.
use crate::error::AppResult;
use crate::repositories::KomponenRepository;
use chrono::NaiveDate;
use sea_orm::DatabaseConnection;

/// Masa kerja dalam BULAN PENUH dari tanggal masuk s/d tanggal
/// acuan (hari pada bulan terakhir belum genap sebulan tidak
/// dihitung).
pub fn masa_kerja_bulan(tanggal_masuk: NaiveDate, acuan: NaiveDate) -> i32 {
    if acuan < tanggal_masuk { return 0; }
    let mut bulan = (acuan.year() - tanggal_masuk.year()) * 12 + (acuan.month() as i32 - tanggal_masuk.month() as i32);
    if acuan.day() < tanggal_masuk.day() { bulan -= 1; }
    bulan.max(0)
}

use chrono::Datelike;

/// Nominal THR Permenaker 6/2016 Pasal 3:
/// masa kerja >= 12 bulan -> 1 x upah sebulan;
/// 1 s/d <12 bulan -> masa/12 x upah sebulan (prorata);
/// < 1 bulan -> 0 (belum berhak).
pub fn hitung_thr(masa_kerja_bulan: i32, upah_sebulan: i64) -> i64 {
    if masa_kerja_bulan < 1 || upah_sebulan <= 0 { return 0; }
    if masa_kerja_bulan >= 12 { return upah_sebulan; }
    ((masa_kerja_bulan as f64 * upah_sebulan as f64) / 12.0).round() as i64
}

/// Upah sebulan seorang karyawan untuk THR & pesangon:
/// pokok + tunjangan tetap tertugaskan (lihat catatan modul).
pub async fn upah_sebulan(db: &DatabaseConnection, karyawan_id: i32, gaji_pokok: i64) -> AppResult<i64> {
    let repo = KomponenRepository::new(db.clone());
    let mut total = gaji_pokok;
    for t in repo.list_penugasan(karyawan_id).await? {
        if !t.aktif { continue; }
        let Some(def) = repo.find_by_id(t.komponen_id).await? else { continue };
        if !def.aktif || def.jenis != "PENGHASILAN" || !def.tetap { continue; }
        let persen_efektif = t.nilai_persen_override.or(def.nilai_persen);
        let nominal_efektif = t.nilai_nominal_override.or(def.nilai_nominal);
        match def.basis.as_str() {
            "NOMINAL" => total += nominal_efektif.unwrap_or(0),
            "PERSEN_POKOK" => {
                let p = persen_efektif.unwrap_or(0.0);
                total += (gaji_pokok as f64 * p / 100.0).round() as i64;
            }
            "MANUAL" => { if let Some(n) = nominal_efektif { total += n; } }
            _ => {}
        }
    }
    Ok(total)
}

/// Bangun daftar penerima (snapshot) untuk satu jadwal: semua
/// karyawan selain Nonaktif, dihitung per tanggal bayar jadwal.
pub async fn bangun_penerima(db: &DatabaseConnection, tanggal_bayar: &str) -> AppResult<Vec<(i32, String, String, i32, i64, i64)>> {
    let tgl = NaiveDate::parse_from_str(tanggal_bayar, "%Y-%m-%d")
        .map_err(|_| crate::error::AppError::bad("tanggal bayar tidak valid"))?;
    let repo = crate::repositories::KaryawanRepository::new(db.clone());
    let mut out = Vec::new();
    for k in repo.list(None, None, None).await? {
        if k.status == "Nonaktif" { continue; }
        let masuk = NaiveDate::parse_from_str(&k.tanggal_masuk, "%Y-%m-%d").unwrap_or(tgl);
        let masa = masa_kerja_bulan(masuk, tgl);
        let upah = upah_sebulan(db, k.id, k.gaji_pokok).await?;
        out.push((k.id, k.nama.clone(), k.divisi.clone(), masa, upah, hitung_thr(masa, upah)));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(s: &str) -> NaiveDate { NaiveDate::parse_from_str(s, "%Y-%m-%d").unwrap() }

    #[test]
    fn prorata_delapan_bulan_contoh_prototipe() {
        // Kriteria: 8 bulan dari upah Rp8 jt = Rp5.333.333.
        assert_eq!(hitung_thr(8, 8_000_000), 5_333_333);
    }
    #[test]
    fn prorata_batas() {
        assert_eq!(hitung_thr(0, 8_000_000), 0);
        assert_eq!(hitung_thr(1, 8_000_000), 666_667);
        assert_eq!(hitung_thr(11, 8_000_000), 7_333_333);
        assert_eq!(hitung_thr(12, 8_000_000), 8_000_000);
        assert_eq!(hitung_thr(35, 8_000_000), 8_000_000);
    }
    #[test]
    fn masa_kerja_bulan_penuh() {
        assert_eq!(masa_kerja_bulan(d("2025-08-09"), d("2026-04-09")), 8);
        assert_eq!(masa_kerja_bulan(d("2025-08-10"), d("2026-04-09")), 7);
        assert_eq!(masa_kerja_bulan(d("2026-04-09"), d("2026-04-09")), 0);
        assert_eq!(masa_kerja_bulan(d("2020-01-31"), d("2026-12-09")), 82);
    }
}
