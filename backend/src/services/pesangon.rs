//! Service pesangon PP 35/2021: tabel masa kerja (Pasal 40 ayat 2
//! & 3) dibaca dari DATA referensi (ref_pesangon_band /
//! ref_upmk_band), pengali dari alasan_phk. Fungsi murni
//! `cari_band` menerima daftar pita agar dapat diuji pada titik
//! batas tanpa basis data.
use crate::error::AppResult;
use crate::repositories::PesangonRepository;
use sea_orm::DatabaseConnection;

/// Cari jumlah bulan untuk masa kerja (bulan) pada daftar pita
/// (min inklusif, max inklusif, None = tanpa batas). 0 bila tidak
/// ada pita yang cocok.
pub fn cari_band(pita: &[(i32, Option<i32>, i32)], masa_kerja_bulan: i32) -> i32 {
    for (min, max, jumlah) in pita {
        if masa_kerja_bulan >= *min && max.map(|m| masa_kerja_bulan <= m).unwrap_or(true) {
            return *jumlah;
        }
    }
    0
}

/// Pita baku PP 35/2021 Pasal 40 ayat (2) — uang pesangon.
pub const PITA_PESANGON: &[(i32, Option<i32>, i32)] = &[
    (0, Some(11), 1), (12, Some(23), 2), (24, Some(35), 3),
    (36, Some(47), 4), (48, Some(59), 5), (60, Some(71), 6),
    (72, Some(83), 7), (84, Some(95), 8), (96, None, 9),
];
/// Pita baku PP 35/2021 Pasal 40 ayat (3) — UPMK.
pub const PITA_UPMK: &[(i32, Option<i32>, i32)] = &[
    (0, Some(35), 0), (36, Some(71), 2), (72, Some(107), 3),
    (108, Some(143), 4), (144, Some(179), 5), (180, Some(215), 6),
    (216, Some(251), 7), (252, Some(287), 8), (288, None, 10),
];

#[derive(Debug, Clone)]
pub struct HasilPesangon {
    pub pengali_pesangon: f64,
    pub pengali_upmk: f64,
    pub masa_kerja_bulan: i32,
    pub upah_sebulan: i64,
    pub bulan_pesangon: i32,
    pub nominal_pesangon: i64,
    pub bulan_upmk: i32,
    pub nominal_upmk: i64,
    pub penggantian_hak: i64,
    pub total: i64,
}

/// Hitung pesangon dari pita referensi di DB + pengali alasan.
/// nominal komponen = bulan_tabel x pengali_alasan x upah,
/// dibulatkan ke rupiah terdekat.
pub async fn hitung_pesangon(db: &DatabaseConnection, masa_kerja_bulan: i32, upah_sebulan: i64, pengali_pesangon: f64, pengali_upmk: f64, penggantian_hak: i64) -> AppResult<HasilPesangon> {
    let repo = PesangonRepository::new(db.clone());
    let pita_p: Vec<(i32, Option<i32>, i32)> = repo.list_band_pesangon().await?.iter().map(|b| (b.min_bulan, b.max_bulan, b.jumlah_bulan)).collect();
    let pita_u: Vec<(i32, Option<i32>, i32)> = repo.list_band_upmk().await?.iter().map(|b| (b.min_bulan, b.max_bulan, b.jumlah_bulan)).collect();
    Ok(hitung_dari_pita(&pita_p, &pita_u, masa_kerja_bulan, upah_sebulan, pengali_pesangon, pengali_upmk, penggantian_hak))
}

pub fn hitung_dari_pita(pita_p: &[(i32, Option<i32>, i32)], pita_u: &[(i32, Option<i32>, i32)], masa_kerja_bulan: i32, upah_sebulan: i64, pengali_pesangon: f64, pengali_upmk: f64, penggantian_hak: i64) -> HasilPesangon {
    let bulan_pesangon = cari_band(pita_p, masa_kerja_bulan);
    let bulan_upmk = cari_band(pita_u, masa_kerja_bulan);
    let nominal_pesangon = (bulan_pesangon as f64 * pengali_pesangon * upah_sebulan as f64).round() as i64;
    let nominal_upmk = (bulan_upmk as f64 * pengali_upmk * upah_sebulan as f64).round() as i64;
    HasilPesangon {
        pengali_pesangon, pengali_upmk, masa_kerja_bulan, upah_sebulan,
        bulan_pesangon, nominal_pesangon, bulan_upmk, nominal_upmk,
        penggantian_hak, total: nominal_pesangon + nominal_upmk + penggantian_hak,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tabel_pesangon_titik_batas() {
        // PP 35/2021 Pasal 40 ayat (2): 1..9 bulan upah.
        assert_eq!(cari_band(PITA_PESANGON, 0), 1);
        assert_eq!(cari_band(PITA_PESANGON, 11), 1);
        assert_eq!(cari_band(PITA_PESANGON, 12), 2);
        assert_eq!(cari_band(PITA_PESANGON, 23), 2);
        assert_eq!(cari_band(PITA_PESANGON, 24), 3);
        assert_eq!(cari_band(PITA_PESANGON, 95), 8);
        assert_eq!(cari_band(PITA_PESANGON, 96), 9);
        assert_eq!(cari_band(PITA_PESANGON, 400), 9);
    }
    #[test]
    fn tabel_upmk_titik_batas() {
        // PP 35/2021 Pasal 40 ayat (3): 0 di bawah 3 tahun, lalu
        // 2..10 bulan upah.
        assert_eq!(cari_band(PITA_UPMK, 0), 0);
        assert_eq!(cari_band(PITA_UPMK, 35), 0);
        assert_eq!(cari_band(PITA_UPMK, 36), 2);
        assert_eq!(cari_band(PITA_UPMK, 71), 2);
        assert_eq!(cari_band(PITA_UPMK, 72), 3);
        assert_eq!(cari_band(PITA_UPMK, 287), 8);
        assert_eq!(cari_band(PITA_UPMK, 288), 10);
        assert_eq!(cari_band(PITA_UPMK, 500), 10);
    }
    #[test]
    fn contoh_lengkap_satu_kasus() {
        // Kasus terdokumentasi: masa kerja 5 tahun 3 bulan
        // (63 bulan), upah sebulan Rp8.000.000, alasan pengali
        // pesangon 1x & UPMK 1x, penggantian hak Rp0.
        // Tabel: pesangon 5-6 tahun = 6 bulan -> Rp48.000.000;
        // UPMK 3-6 tahun = 2 bulan -> Rp16.000.000; total 64 jt.
        let h = hitung_dari_pita(PITA_PESANGON, PITA_UPMK, 63, 8_000_000, 1.0, 1.0, 0);
        assert_eq!(h.bulan_pesangon, 6);
        assert_eq!(h.nominal_pesangon, 48_000_000);
        assert_eq!(h.bulan_upmk, 2);
        assert_eq!(h.nominal_upmk, 16_000_000);
        assert_eq!(h.total, 64_000_000);
        // Pengali 0,5x (efisiensi karena kerugian):
        let h2 = hitung_dari_pita(PITA_PESANGON, PITA_UPMK, 63, 8_000_000, 0.5, 1.0, 1_000_000);
        assert_eq!(h2.nominal_pesangon, 24_000_000);
        assert_eq!(h2.total, 24_000_000 + 16_000_000 + 1_000_000);
    }
}
