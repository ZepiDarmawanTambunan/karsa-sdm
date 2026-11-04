//! Resolusi JADWAL KERJA (Service) — logika murni fixed vs shift.
//!
//! Aturan resolusi saat check-in untuk (karyawan, tanggal):
//! 1. Bila ada ROSTER shift untuk karyawan+tanggal itu → pakai shift
//!    tersebut (roster selalu mengalahkan pola tetap).
//! 2. Selain itu pakai pola TETAP aktif perusahaan. Bila tanggal itu
//!    BUKAN hari kerja pola tetap, check-in tetap dicatat dengan
//!    jadwal pola tetap sebagai acuan, ditandai
//!    `di_luar_hari_kerja = true` (keterangan di baris absensi) —
//!    status Hadir/Terlambat tetap dihitung dari jam pola tetap.
//! 3. Bila pola TETAP pun tidak ada (DB lama sebelum seed jam kerja),
//!    jatuh ke bawaan terbangun: Senin-Jumat 08:00-17:00, toleransi 0
//!    — persis perilaku lama sebelum fitur ini ada.
//!
//! Status Terlambat TIDAK lagi hardcode 08:00: terlambat bila
//! jam check-in > jam_masuk jadwal berlaku + toleransi_menit.
//!
//! Semua fungsi di sini MURNI (input tanggal & jam sebagai nilai),
//! supaya teruji unit tanpa bergantung pada jam dinding.
use chrono::{Datelike, NaiveDate};

/// Sumber jadwal apa adanya (dari baris jam_kerja).
#[derive(Debug, Clone, PartialEq)]
pub struct Pola {
    pub nama: String,
    pub jam_masuk: String,
    pub jam_keluar: String,
    pub lintas_hari: bool,
    pub toleransi_menit: i32,
    /// "1,2,3,4,5" (ISO weekday: Senin=1 .. Minggu=7); hanya TETAP.
    pub hari_kerja: Option<String>,
}

/// Jadwal hasil resolusi untuk satu check-in.
#[derive(Debug, Clone, PartialEq)]
pub struct JadwalBerlaku {
    pub nama: String,
    pub jam_masuk: String,
    pub jam_keluar: String,
    pub lintas_hari: bool,
    pub toleransi_menit: i32,
    pub di_luar_hari_kerja: bool,
}

pub const NAMA_TETAP_BAWAAN: &str = "Tetap (Senin-Jumat)";

pub fn pola_tetap_bawaan() -> Pola {
    Pola {
        nama: NAMA_TETAP_BAWAAN.to_string(),
        jam_masuk: "08:00".to_string(),
        jam_keluar: "17:00".to_string(),
        lintas_hari: false,
        toleransi_menit: 0,
        hari_kerja: Some("1,2,3,4,5".to_string()),
    }
}

/// "HH:MM" -> menit sejak 00:00. Nilai tak valid dianggap 0
/// (input dari DB/validator selalu valid; fungsi ini defensif saja).
pub fn menit(jam: &str) -> i32 {
    let mut p = jam.split(':');
    let h: i32 = p.next().and_then(|s| s.parse().ok()).unwrap_or(0);
    let m: i32 = p.next().and_then(|s| s.parse().ok()).unwrap_or(0);
    h * 60 + m
}

fn adalah_hari_kerja(pola: &Pola, tanggal: NaiveDate) -> bool {
    let Some(hk) = &pola.hari_kerja else { return true };
    if hk.trim().is_empty() { return true; }
    let wd = tanggal.weekday().number_from_monday();
    hk.split(',').any(|s| s.trim().parse::<u32>() == Ok(wd))
}

/// Resolusi: roster (bila ada) mengalahkan pola tetap.
pub fn resolusi(roster: Option<Pola>, tetap: Option<Pola>, tanggal: NaiveDate) -> JadwalBerlaku {
    if let Some(p) = roster {
        return JadwalBerlaku {
            nama: p.nama, jam_masuk: p.jam_masuk, jam_keluar: p.jam_keluar,
            lintas_hari: p.lintas_hari, toleransi_menit: p.toleransi_menit,
            di_luar_hari_kerja: false,
        };
    }
    let p = tetap.unwrap_or_else(pola_tetap_bawaan);
    let luar = !adalah_hari_kerja(&p, tanggal);
    JadwalBerlaku {
        nama: p.nama, jam_masuk: p.jam_masuk, jam_keluar: p.jam_keluar,
        lintas_hari: p.lintas_hari, toleransi_menit: p.toleransi_menit,
        di_luar_hari_kerja: luar,
    }
}

/// Terlambat bila menit check-in melewati jam masuk + toleransi.
pub fn terlambat(jam_checkin: &str, jadwal: &JadwalBerlaku) -> bool {
    menit(jam_checkin) > menit(&jadwal.jam_masuk) + jadwal.toleransi_menit
}

pub fn status_checkin(jam_checkin: &str, jadwal: &JadwalBerlaku) -> &'static str {
    if terlambat(jam_checkin, jadwal) { "Terlambat" } else { "Hadir" }
}

/// Hitung lembur (jam desimal, 2 angka belakang) saat check-out.
/// Acuan: snapshot jadwal baris absensi (jam masuk/keluar jadwal).
/// Jadwal lintas hari dikenali dari snapshot: jam keluar jadwal <=
/// jam masuk jadwal (mis. 23:00 -> 07:00), atau kolom lintas_hari.
/// `checkout_hari_berikutnya`: true bila tanggal check-out adalah
/// hari setelah tanggal check-in (kasus shift malam).
pub fn hitung_lembur_jam(jam_masuk_jadwal: &str, jam_keluar_jadwal: &str, lintas_hari: bool, jam_checkout: &str, checkout_hari_berikutnya: bool) -> f64 {
    let masuk = menit(jam_masuk_jadwal);
    let mut selesai = menit(jam_keluar_jadwal);
    let lintas = lintas_hari || selesai <= masuk;
    if lintas { selesai += 1440; }
    let mut aktual = menit(jam_checkout);
    if checkout_hari_berikutnya {
        aktual += 1440;
    } else if lintas && aktual < masuk {
        // Check-out lewat tengah malam pada baris tanggal yang sama
        // (mis. check-in 23:10, check-out 07:20 keesokan paginya
        // tetapi baris dicari dari tanggal check-in).
        aktual += 1440;
    }
    let lebih = aktual - selesai;
    if lebih <= 0 { 0.0 } else { ((lebih as f64 / 60.0) * 100.0).round() / 100.0 }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tetap(toleransi: i32) -> JadwalBerlaku {
        JadwalBerlaku { nama: "Tetap".into(), jam_masuk: "08:00".into(), jam_keluar: "17:00".into(), lintas_hari: false, toleransi_menit: toleransi, di_luar_hari_kerja: false }
    }

    #[test]
    fn toleransi_menggeser_batas_terlambat() {
        let j = tetap(15);
        assert_eq!(status_checkin("08:10", &j), "Hadir");
        assert_eq!(status_checkin("08:15", &j), "Hadir");
        assert_eq!(status_checkin("08:20", &j), "Terlambat");
        let j0 = tetap(0);
        assert_eq!(status_checkin("08:00", &j0), "Hadir");
        assert_eq!(status_checkin("08:01", &j0), "Terlambat");
    }

    #[test]
    fn roster_mengalahkan_pola_tetap() {
        // 2026-12-07 adalah Senin.
        let senin = NaiveDate::from_ymd_opt(2026, 12, 7).unwrap();
        let shift = Pola { nama: "Malam".into(), jam_masuk: "23:00".into(), jam_keluar: "07:00".into(), lintas_hari: true, toleransi_menit: 0, hari_kerja: None };
        let hasil = resolusi(Some(shift), Some(pola_tetap_bawaan()), senin);
        assert_eq!(hasil.nama, "Malam");
        assert!(hasil.lintas_hari);
        assert!(!hasil.di_luar_hari_kerja);
        assert_eq!(status_checkin("23:05", &hasil), "Terlambat");
        assert_eq!(status_checkin("22:55", &hasil), "Hadir");
    }

    #[test]
    fn akhir_pekan_di_luar_hari_kerja_tetap() {
        // 2026-12-05 adalah Sabtu.
        let sabtu = NaiveDate::from_ymd_opt(2026, 12, 5).unwrap();
        let hasil = resolusi(None, Some(pola_tetap_bawaan()), sabtu);
        assert!(hasil.di_luar_hari_kerja);
        assert_eq!(hasil.jam_masuk, "08:00");
        let senin = NaiveDate::from_ymd_opt(2026, 12, 7).unwrap();
        assert!(!resolusi(None, Some(pola_tetap_bawaan()), senin).di_luar_hari_kerja);
        // Tanpa pola tetap di DB: bawaan terbangun berlaku.
        let bawaan = resolusi(None, None, senin);
        assert_eq!(bawaan.nama, NAMA_TETAP_BAWAAN);
    }

    #[test]
    fn lembur_shift_malam_lintas_hari() {
        // Jadwal 23:00 -> 07:00; check-out 07:30 hari berikutnya = 0.5 jam lembur.
        assert_eq!(hitung_lembur_jam("23:00", "07:00", true, "07:30", true), 0.5);
        // Pulang lebih awal: tidak ada lembur.
        assert_eq!(hitung_lembur_jam("23:00", "07:00", true, "06:30", true), 0.0);
        // Tepat waktu: 0.
        assert_eq!(hitung_lembur_jam("23:00", "07:00", true, "07:00", true), 0.0);
        // Check-out 08:00 = 1 jam lembur.
        assert_eq!(hitung_lembur_jam("23:00", "07:00", true, "08:00", true), 1.0);
    }

    #[test]
    fn lembur_pola_tetap_biasa() {
        assert_eq!(hitung_lembur_jam("08:00", "17:00", false, "19:00", false), 2.0);
        assert_eq!(hitung_lembur_jam("08:00", "17:00", false, "17:00", false), 0.0);
        assert_eq!(hitung_lembur_jam("08:00", "17:00", false, "16:30", false), 0.0);
        assert_eq!(hitung_lembur_jam("08:00", "17:00", false, "17:45", false), 0.75);
    }
}
