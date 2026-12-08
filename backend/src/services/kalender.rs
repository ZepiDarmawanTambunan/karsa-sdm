//! KALENDER & SALDO CUTI (migrasi 010, Rancangan Bab 6).
//!
//! - Jumlah hari pengajuan dihitung menurut satuan_kuota jenisnya:
//!   HARI_KERJA = Senin–Jumat di luar hari libur aktif terdaftar;
//!   KALENDER = hari kalender inklusif (untuk jenis berkuota hari
//!   kalender seperti Melahirkan 90 hari / Haji 40 hari).
//! - Saldo dibuat LAZY: baris saldo_cuti tahun berjalan dibuat saat
//!   pertama dibutuhkan (pengajuan/daftar saldo), dari kuota master.
//! - Pengecekan saldo memperhitungkan hari yang sedang "dipesan"
//!   pengajuan lain yang masih menunggu (belum terpakai resmi),
//!   agar dua pengajuan bersamaan tidak bisa sama-sama lolos.
//! - Konsumsi resmi (terpakai) terjadi HANYA saat persetujuan final
//!   dan dijaga flag saldo_dikonsumsi di baris cuti (idempotent).
use crate::entities::{cuti::Model as CutiModel, jenis_cuti::Model as JenisCutiModel, saldo_cuti::Model as SaldoModel};
use crate::error::{AppError, AppResult};
use crate::repositories::KalenderRepository;
use chrono::{Datelike, NaiveDate, Weekday};
use sea_orm::DatabaseConnection;

/// Hitung jumlah hari pengajuan menurut satuan kuota jenis.
/// tanggal_libur: daftar tanggal (YYYY-MM-DD) hari libur aktif.
pub fn jumlah_hari_pengajuan(jenis: &JenisCutiModel, mulai: &str, selesai: &str, tanggal_libur: &[String]) -> f64 {
    let (Ok(m), Ok(s)) = (
        NaiveDate::parse_from_str(mulai, "%Y-%m-%d"),
        NaiveDate::parse_from_str(selesai, "%Y-%m-%d"),
    ) else { return 0.0 };
    if s < m { return 0.0; }
    if jenis.satuan_kuota == "KALENDER" {
        return (s - m).num_days() as f64 + 1.0;
    }
    // HARI_KERJA (bawaan): Senin–Jumat, bukan hari libur terdaftar.
    let mut n = 0.0;
    let mut d = m;
    while d <= s {
        let akhir_pekan = matches!(d.weekday(), Weekday::Sat | Weekday::Sun);
        let libur = tanggal_libur.iter().any(|t| t == &d.format("%Y-%m-%d").to_string());
        if !akhir_pekan && !libur { n += 1.0; }
        d += chrono::Duration::days(1);
    }
    n
}

/// Ambil saldo tahun berjalan; buat lazy dari kuota master bila
/// belum ada. Jenis tanpa kuota mengembalikan None.
pub async fn saldo_atau_buat(db: &DatabaseConnection, karyawan_id: i32, jenis: &JenisCutiModel, tahun: i32) -> AppResult<Option<SaldoModel>> {
    let Some(kuota) = jenis.kuota_hari else { return Ok(None) };
    let repo = KalenderRepository::new(db.clone());
    if let Some(s) = repo.find_saldo(karyawan_id, jenis.id, tahun).await? {
        return Ok(Some(s));
    }
    // Dibawa (carry-over) tidak otomatis dihitung di versi ini:
    // saldo tahun baru mulai dari kuota master penuh (dokumentasikan
    // di PENJELASAN_KODE — kebijakan carry-over belum diatur user).
    Ok(Some(repo.buat_saldo(karyawan_id, jenis.id, tahun, kuota, 0.0).await?))
}

/// Sisa saldo efektif = kuota_awal + dibawa - terpakai - dipesan
/// (hari pengajuan lain yang masih menunggu untuk jenis & tahun
/// yang sama). None untuk jenis tanpa kuota (selalu boleh).
pub async fn sisa_saldo(db: &DatabaseConnection, karyawan_id: i32, jenis: &JenisCutiModel, tahun: i32, kecuali_cuti_id: Option<i32>) -> AppResult<Option<f64>> {
    let Some(saldo) = saldo_atau_buat(db, karyawan_id, jenis, tahun).await? else { return Ok(None) };
    let repo_cuti = crate::repositories::CutiRepository::new(db.clone());
    let menunggu = repo_cuti.list_menunggu_karyawan_jenis(karyawan_id, jenis.id, tahun).await?;
    let dipesan: f64 = menunggu.iter()
        .filter(|c| Some(c.id) != kecuali_cuti_id)
        .map(|c| c.jumlah_hari.unwrap_or(0.0))
        .sum();
    Ok(Some(saldo.kuota_awal + saldo.dibawa - saldo.terpakai - dipesan))
}

/// Tolak (400) bila pengajuan melebihi sisa saldo jenis berkuota.
pub async fn cek_saldo_cukup(db: &DatabaseConnection, karyawan_id: i32, jenis: &JenisCutiModel, tahun: i32, jumlah_hari: f64, kecuali_cuti_id: Option<i32>) -> AppResult<()> {
    if let Some(sisa) = sisa_saldo(db, karyawan_id, jenis, tahun, kecuali_cuti_id).await? {
        if jumlah_hari > sisa {
            return Err(AppError::bad(format!(
                "saldo {} tidak mencukupi: sisa {} hari, pengajuan {} hari",
                jenis.nama, format_angka(sisa), format_angka(jumlah_hari))));
        }
    }
    Ok(())
}

/// Konsumsi saldo saat persetujuan final — idempotent lewat flag
/// saldo_dikonsumsi pada baris cuti.
pub async fn konsumsi_saldo(db: &DatabaseConnection, cuti: &CutiModel) -> AppResult<()> {
    if cuti.saldo_dikonsumsi { return Ok(()); }
    let (Some(jenis_id), Some(jumlah)) = (cuti.jenis_cuti_id, cuti.jumlah_hari) else { return Ok(()) };
    let repo = KalenderRepository::new(db.clone());
    let Some(jenis) = repo.find_jenis_by_id(jenis_id).await? else { return Ok(()) };
    if jenis.kuota_hari.is_none() { return Ok(()); }
    let tahun = cuti.tanggal_mulai.get(..4).and_then(|t| t.parse::<i32>().ok()).unwrap_or(0);
    if let Some(saldo) = saldo_atau_buat(db, cuti.karyawan_id, &jenis, tahun).await? {
        repo.tambah_terpakai(saldo.id, jumlah).await?;
    }
    crate::repositories::CutiRepository::new(db.clone()).set_saldo_dikonsumsi(cuti.id, true).await?;
    Ok(())
}

/// Format angka hari tanpa ,0 yang mengganggu (12 -> "12", 1.5 -> "1.5").
pub fn format_angka(v: f64) -> String {
    if v.fract() == 0.0 { format!("{}", v as i64) } else { format!("{}", v) }
}

/// Tahun dari tanggal mulai pengajuan (untuk pengelompokan saldo).
pub fn tahun_dari(tanggal: &str) -> i32 {
    tanggal.get(..4).and_then(|t| t.parse::<i32>().ok()).unwrap_or_else(|| chrono::Local::now().year())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn jenis(satuan: &str) -> JenisCutiModel {
        JenisCutiModel {
            id: 1, kode: "TAHUNAN".into(), nama: "Cuti Tahunan".into(),
            kuota_hari: Some(12.0), satuan_kuota: satuan.into(), berbayar: true,
            butuh_lampiran: false, kategori_lampiran: None, khusus_gender: None,
            pengurang_kuota_tahunan: false, aktif: true, urutan: 1,
        }
    }

    #[test]
    fn hari_kerja_melewati_akhir_pekan_dan_libur() {
        // Jumat 2026-12-04 s/d Senin 2026-12-07: hari kerja = Jumat
        // + Senin = 2 (Sabtu/Minggu tidak dihitung).
        let j = jenis("HARI_KERJA");
        assert_eq!(jumlah_hari_pengajuan(&j, "2026-12-04", "2026-12-07", &[]), 2.0);
        // Senin adalah hari libur terdaftar -> hanya Jumat.
        let libur = vec!["2026-12-07".to_string()];
        assert_eq!(jumlah_hari_pengajuan(&j, "2026-12-04", "2026-12-07", &libur), 1.0);
    }

    #[test]
    fn hari_kalender_inklusif() {
        let j = jenis("KALENDER");
        assert_eq!(jumlah_hari_pengajuan(&j, "2026-12-04", "2026-12-07", &[]), 4.0);
        assert_eq!(jumlah_hari_pengajuan(&j, "2026-12-04", "2026-12-04", &[]), 1.0);
    }
}
