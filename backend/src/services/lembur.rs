//! LEMBUR (migrasi 009, Rancangan Bab 5) — perhitungan MURNI:
//!
//! - Upah sejam = upah sebulan / pembagi parameter (bawaan 173).
//! - Upah sebulan = gaji pokok + tunjangan TETAP. Bila tunjangan
//!   tetap < dasar_min_persen (bawaan 75%) dari gaji pokok, dasar
//!   perhitungan = dasar_min_persen x (pokok + tunjangan tetap)
//!   (Kepmenakertrans 102/2004 sebagaimana dikutip dokumen).
//! - HARI_KERJA: jam pertama x pengali_1 (1,5), sisanya x pengali_2 (2).
//! - HARI_LIBUR (istirahat mingguan / libur resmi):
//!   pola 6 hari kerja: 7 jam pertama x pengali_libur_1 (2),
//!   jam ke-8 x pengali_libur_2 (3), jam ke-9–10 x pengali_libur_3 (4);
//!   pola 5 hari kerja: 8 jam pertama x 2, jam ke-9 x 3,
//!   jam ke-10–11 x 4. Jam di luar pola dibayar pengali tertinggi.
//!
//! Hasil hitung disimpan sebagai snapshot di baris lembur (segmen
//! per pengali di lembur_segm) — perubahan parameter sesudahnya
//! tidak mengubah pengajuan lama.
use crate::services::parameter::KonteksLembur;

#[derive(Debug, Clone, PartialEq)]
pub struct SegmenHitung {
    pub pengali: f64,
    pub jam: f64,
    pub jumlah: i64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct HasilLembur {
    pub dasar_upah: i64,
    pub upah_sejam: i64,
    pub total_jam: f64,
    pub segmen: Vec<SegmenHitung>,
    pub total_upah: i64,
}

/// Dasar upah sebulan untuk lembur, menerapkan aturan dasar minimum.
/// Dasar upah sebulan untuk lembur (dokumen Bab 5.1 / Kepmenaker
/// 102/2004): pokok + tunjangan TETAP. Bila komponen tetap itu <
/// `dasar_min_persen`% dari KESELURUHAN upah (pokok + semua
/// penghasilan, termasuk tidak tetap), dasar = persen itu x total.
pub fn dasar_upah_sebulan(gaji_pokok: i64, tunjangan_tetap: i64, total_upah: i64, dasar_min_persen: f64) -> i64 {
    let tetap = gaji_pokok + tunjangan_tetap;
    let total = total_upah.max(tetap);
    if (tetap as f64) < (total as f64) * dasar_min_persen / 100.0 {
        (total as f64 * dasar_min_persen / 100.0).round() as i64
    } else {
        tetap
    }
}

/// Durasi MENIT dari "HH:MM" ke "HH:MM"; selesai <= mulai berarti
/// lewat tengah malam (+24 jam). None bila format tak terparse.
pub fn durasi_menit(jam_mulai: &str, jam_selesai: &str) -> Option<i32> {
    let ke_menit = |s: &str| -> Option<i64> {
        let (h, m) = s.split_once(':')?;
        Some(h.parse::<i64>().ok()? * 60 + m.parse::<i64>().ok()?)
    };
    let mulai = ke_menit(jam_mulai)?;
    let mut selesai = ke_menit(jam_selesai)?;
    if selesai <= mulai { selesai += 24 * 60; }
    Some((selesai - mulai) as i32)
}

/// Aturan bayar lembur (migrasi 024), MURNI:
/// 1. dasar = min(durasi realisasi bila ada, durasi rencana) —
///    lembur melebihi rencana tidak dibayar tanpa persetujuan baru;
/// 2. dasar < minimum_menit -> 0 (di bawah minimum tidak dihitung);
/// 3. dibulatkan ke BAWAH ke kelipatan pembulatan_menit terdekat
///    (pembulatan 1 = tanpa pembulatan berarti).
pub fn durasi_dibayar_menit(rencana_menit: i32, realisasi_menit: Option<i32>, minimum_menit: i32, pembulatan_menit: i32) -> i32 {
    let dasar = match realisasi_menit {
        Some(r) => r.min(rencana_menit),
        None => rencana_menit,
    };
    if dasar < minimum_menit.max(0) { return 0; }
    let p = pembulatan_menit.max(1);
    dasar - (dasar % p)
}

/// Durasi jam dari "HH:MM" ke "HH:MM"; selesai <= mulai berarti
/// lewat tengah malam (+24 jam). None bila format tak terparse.
pub fn durasi_jam(jam_mulai: &str, jam_selesai: &str) -> Option<f64> {
    let ke_menit = |s: &str| -> Option<i64> {
        let (h, m) = s.split_once(':')?;
        Some(h.parse::<i64>().ok()? * 60 + m.parse::<i64>().ok()?)
    };
    let mulai = ke_menit(jam_mulai)?;
    let mut selesai = ke_menit(jam_selesai)?;
    if selesai <= mulai { selesai += 24 * 60; }
    Some((selesai - mulai) as f64 / 60.0)
}

fn tambah_segmen(segmen: &mut Vec<SegmenHitung>, pengali: f64, jam: f64, upah_sejam: i64) {
    if jam <= 0.0 { return; }
    let jumlah = (jam * pengali * upah_sejam as f64).round() as i64;
    segmen.push(SegmenHitung { pengali, jam, jumlah });
}

/// Hitung lembur MURNI dari dasar upah sebulan + total jam.
pub fn hitung_lembur(dasar_upah: i64, total_jam: f64, jenis: &str, pola: &str, konteks: &KonteksLembur) -> HasilLembur {
    let upah_sejam = (dasar_upah as f64 / konteks.pembagi).round() as i64;
    let mut segmen: Vec<SegmenHitung> = Vec::new();
    let mut sisa = total_jam.max(0.0);
    if jenis == "HARI_LIBUR" {
        // (kuota jam pada pengali ini) per pola hari libur.
        let pola_kuota: [(f64, f64); 3] = if pola == "5_HARI" {
            [(8.0, konteks.pengali_libur_1), (1.0, konteks.pengali_libur_2), (2.0, konteks.pengali_libur_3)]
        } else {
            [(7.0, konteks.pengali_libur_1), (1.0, konteks.pengali_libur_2), (2.0, konteks.pengali_libur_3)]
        };
        for (kuota, pengali) in pola_kuota {
            let ambil = sisa.min(kuota);
            tambah_segmen(&mut segmen, pengali, ambil, upah_sejam);
            sisa -= ambil;
        }
        // Kelebihan jam di luar pola: pengali tertinggi.
        tambah_segmen(&mut segmen, konteks.pengali_libur_3, sisa, upah_sejam);
    } else {
        let pertama = sisa.min(1.0);
        tambah_segmen(&mut segmen, konteks.pengali_1, pertama, upah_sejam);
        tambah_segmen(&mut segmen, konteks.pengali_2, sisa - pertama, upah_sejam);
    }
    let total_upah: i64 = segmen.iter().map(|s| s.jumlah).sum();
    HasilLembur { dasar_upah, upah_sejam, total_jam, segmen, total_upah }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn konteks() -> KonteksLembur {
        KonteksLembur {
            pengali_1: 1.5, pengali_2: 2.0,
            pengali_libur_1: 2.0, pengali_libur_2: 3.0, pengali_libur_3: 4.0,
            pembagi: 173.0, dasar_min_persen: 75.0,
            maks_jam_hari: 4.0, maks_jam_minggu: 18.0,
            mode: "PENGAJUAN".to_string(), minimum_menit: 0,
            pembulatan_menit: 1, batas_hari_pengajuan: 0,
        }
    }

    #[test]
    fn durasi_dibayar_aturan_migrasi_024() {
        // Tanpa realisasi: rencana yang dibayar.
        assert_eq!(durasi_dibayar_menit(180, None, 0, 1), 180);
        // Realisasi lebih pendek dari rencana: realisasi dibayar.
        assert_eq!(durasi_dibayar_menit(180, Some(120), 0, 1), 120);
        // Realisasi lebih panjang: dibatasi rencana.
        assert_eq!(durasi_dibayar_menit(180, Some(240), 0, 1), 180);
        // Pembulatan 30 ke bawah: 74 -> 60; 90 -> 90.
        assert_eq!(durasi_dibayar_menit(74, None, 0, 30), 60);
        assert_eq!(durasi_dibayar_menit(90, None, 0, 30), 90);
        // Minimum 30: 20 -> 0; tepat 30 -> 30.
        assert_eq!(durasi_dibayar_menit(20, None, 30, 1), 0);
        assert_eq!(durasi_dibayar_menit(30, None, 30, 1), 30);
        // Gabungan: realisasi 100, minimum 30, bulat 30 -> 90.
        assert_eq!(durasi_dibayar_menit(180, Some(100), 30, 30), 90);
        // Durasi menit lintas malam.
        assert_eq!(durasi_menit("22:00", "01:00"), Some(180));
        assert_eq!(durasi_menit("17:00", "20:30"), Some(210));
    }

    #[test]
    fn jangkar_dokumen_upah_sejam_50rb() {
        // Jangkar dokumen Bab 5.3: upah sebulan 8.650.000 -> sejam
        // tepat 50.000; hari kerja 3 jam = 275.000.
        let h = hitung_lembur(8_650_000, 3.0, "HARI_KERJA", "5_HARI", &konteks());
        assert_eq!(h.upah_sejam, 50_000);
        assert_eq!(h.total_upah, 275_000);
        assert_eq!(h.segmen.len(), 2);
        assert_eq!(h.segmen[0].jumlah, 75_000);
        assert_eq!(h.segmen[1].jumlah, 200_000);
    }

    #[test]
    fn jangkar_dokumen_libur_6_hari_9_jam() {
        // Hari libur pola 6 hari, 9 jam: 7x2 + 1x3 + 1x4 = 21 x 50.000
        // = 1.050.000.
        let h = hitung_lembur(8_650_000, 9.0, "HARI_LIBUR", "6_HARI", &konteks());
        assert_eq!(h.total_upah, 1_050_000);
        assert_eq!(h.segmen.len(), 3);
    }

    #[test]
    fn libur_5_hari_10_jam() {
        // 8x2 + 1x3 + 1x4 = 23 x 50.000 = 1.150.000.
        let h = hitung_lembur(8_650_000, 10.0, "HARI_LIBUR", "5_HARI", &konteks());
        assert_eq!(h.total_upah, 1_150_000);
    }

    #[test]
    fn dasar_minimum_75_persen() {
        // Tanpa tunjangan tetap: dasar = 75% x pokok.
        // Hanya pokok (tanpa tunjangan apa pun): dasar = 100% pokok.
        assert_eq!(dasar_upah_sebulan(8_650_000, 0, 8_650_000, 75.0), 8_650_000);
        // Pokok + tunjangan tetap saja: dasar = pokok + tunjangan.
        assert_eq!(dasar_upah_sebulan(8_000_000, 7_000_000, 15_000_000, 75.0), 15_000_000);
        // Ada tunjangan tidak tetap besar: tetap 11jt < 75% x total
        // 20jt -> dasar = 75% x 20jt = 15jt.
        assert_eq!(dasar_upah_sebulan(10_000_000, 1_000_000, 20_000_000, 75.0), 15_000_000);
    }

    #[test]
    fn durasi_lintas_malam() {
        assert_eq!(durasi_jam("17:00", "20:30"), Some(3.5));
        assert_eq!(durasi_jam("22:00", "01:00"), Some(3.0));
        assert_eq!(durasi_jam("08:00", "08:00"), Some(24.0));
        assert_eq!(durasi_jam("xx", "20:00"), None);
    }
}
