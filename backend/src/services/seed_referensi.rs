//! SEED REFERENSI pengembangan Indonesia (migrasi 007–012) —
//! berjalan setiap start aplikasi, idempotent per bagian:
//!
//! 1. Parameter sistem bawaan (versi awal setiap kunci; tidak pernah
//!    menimpa versi yang sudah ada).
//! 2. Tabel referensi pajak sebagai DATA: ref_ptkp (PMK 101/2016),
//!    ref_tarif_pasal17 (UU PPh Pasal 17), ref_tarif_ter lengkap
//!    kategori A (44 lapisan), B (40), C (41) dari Lampiran
//!    PP 58/2023 jo. PMK 168/2023. Kedua dokumen sumber proyek hanya
//!    mendokumentasikan LAPISAN CONTOH; tabel lengkap di sini adalah
//!    transkripsi lampiran resmi (sumber publik calcuid.com yang
//!    menyalin Lampiran PP 58/2023) yang DIVERIFIKASI SILANG terhadap
//!    SEMUA lapisan jangkar yang terdokumentasi di dokumen rancangan
//!    & file referensi (A: 0% s.d. 5,4jt; 0,25% 5,65jt; 1,5% 8,55jt;
//!    1,75% 9,65jt; 5% 13,75jt; 6% 15,1jt; 7% 16,95jt — B: 0% 6,2jt;
//!    5% 14,95jt; 7% 18,45jt; 9% 26jt; 15% 41,1jt — C: 0% 6,6jt)
//!    dan cocok 100%. Tetap wajib diverifikasi ke lampiran resmi
//!    pajak.go.id sebelum produksi (lihat README).
//! 3. Master jenis cuti Indonesia (PP 35/2021 Pasal 40–43, UU Cipta
//!    Kerja) sebagai DATA.
//! 4. Hari libur nasional + cuti bersama 2026 (SKB 3 Menteri) —
//!    DATA AWAL yang dapat diubah Admin HR/Manajer.
//! 5. Pemetaan data lama: cuti ber-jenis teks -> master (sekaligus
//!    menghitung jumlah hari & mengonsumsi saldo baris Disetujui).
//! 6. Data CONTOH untuk testing user (hanya menyentuh karyawan seed
//!    bawaan, dikenali dari email): atasan, variasi status PTKP,
//!    saldo tahun berjalan, kontrak contoh, lembur contoh, komponen
//!    gaji contoh + penugasannya.
//! 7. Penyesuaian status berjenjang SATU KALI (berpenanda): baris
//!    MENUNGGU_HR milik karyawan ber-atasan -> MENUNGGU_ATASAN.
use crate::repositories::*;
use crate::services::{kalender, lembur as svc_lembur, parameter as svc_parameter, persetujuan};
use chrono::{Datelike, Duration, Local};
use sea_orm::DatabaseConnection;

const BERLAKU_AWAL: &str = "2024-01-01";
const ALASAN_AWAL: &str = "Nilai awal bawaan sistem (seed)";

struct DefParam {
    kunci: &'static str, nilai: &'static str, satuan: &'static str,
    kelompok: &'static str, label: &'static str, jenis: &'static str,
    regulasi: Option<&'static str>, sumber: Option<&'static str>,
    min: Option<f64>, maks: Option<f64>,
}

const PARAM_BAWAAN: &[DefParam] = &[
    DefParam { kunci: "bpjs_kes.persen_perusahaan", nilai: "4", satuan: "PERSEN", kelompok: "BPJS Kesehatan", label: "BPJS Kesehatan — iuran perusahaan", jenis: "REGULASI", regulasi: Some("4"), sumber: Some("PP 82/2018 jo. Perpres 64/2020"), min: Some(0.0), maks: Some(100.0) },
    DefParam { kunci: "bpjs_kes.persen_karyawan", nilai: "1", satuan: "PERSEN", kelompok: "BPJS Kesehatan", label: "BPJS Kesehatan — iuran karyawan", jenis: "REGULASI", regulasi: Some("1"), sumber: Some("PP 82/2018 jo. Perpres 64/2020"), min: Some(0.0), maks: Some(100.0) },
    DefParam { kunci: "bpjs_kes.plafon_dasar", nilai: "12000000", satuan: "RUPIAH", kelompok: "BPJS Kesehatan", label: "BPJS Kesehatan — plafon dasar penghasilan per bulan", jenis: "REGULASI", regulasi: Some("12000000"), sumber: Some("Perpres 64/2020"), min: Some(0.0), maks: None },
    DefParam { kunci: "bpjs_tk.jht.persen_perusahaan", nilai: "3.7", satuan: "PERSEN", kelompok: "BPJS Ketenagakerjaan", label: "JHT — iuran perusahaan", jenis: "REGULASI", regulasi: Some("3.7"), sumber: Some("PP 46/2015"), min: Some(0.0), maks: Some(100.0) },
    DefParam { kunci: "bpjs_tk.jht.persen_karyawan", nilai: "2", satuan: "PERSEN", kelompok: "BPJS Ketenagakerjaan", label: "JHT — iuran karyawan", jenis: "REGULASI", regulasi: Some("2"), sumber: Some("PP 46/2015"), min: Some(0.0), maks: Some(100.0) },
    DefParam { kunci: "bpjs_tk.jkk.kelas_perusahaan", nilai: "2", satuan: "KELAS", kelompok: "BPJS Ketenagakerjaan", label: "JKK — kelas risiko terpilih perusahaan (bawaan bila karyawan belum dipetakan)", jenis: "KEBIJAKAN", regulasi: None, sumber: Some("PP 44/2015 (kelas menurut kelompok jenis usaha)"), min: Some(1.0), maks: Some(5.0) },
    DefParam { kunci: "bpjs_tk.jkk.tarif_kelas_1", nilai: "0.24", satuan: "PERSEN", kelompok: "BPJS Ketenagakerjaan", label: "JKK — tarif kelas I (sangat rendah)", jenis: "REGULASI", regulasi: Some("0.24"), sumber: Some("PP 44/2015"), min: Some(0.0), maks: Some(100.0) },
    DefParam { kunci: "bpjs_tk.jkk.tarif_kelas_2", nilai: "0.54", satuan: "PERSEN", kelompok: "BPJS Ketenagakerjaan", label: "JKK — tarif kelas II (rendah)", jenis: "REGULASI", regulasi: Some("0.54"), sumber: Some("PP 44/2015"), min: Some(0.0), maks: Some(100.0) },
    DefParam { kunci: "bpjs_tk.jkk.tarif_kelas_3", nilai: "0.89", satuan: "PERSEN", kelompok: "BPJS Ketenagakerjaan", label: "JKK — tarif kelas III (sedang)", jenis: "REGULASI", regulasi: Some("0.89"), sumber: Some("PP 44/2015"), min: Some(0.0), maks: Some(100.0) },
    DefParam { kunci: "bpjs_tk.jkk.tarif_kelas_4", nilai: "1.27", satuan: "PERSEN", kelompok: "BPJS Ketenagakerjaan", label: "JKK — tarif kelas IV (tinggi)", jenis: "REGULASI", regulasi: Some("1.27"), sumber: Some("PP 44/2015"), min: Some(0.0), maks: Some(100.0) },
    DefParam { kunci: "bpjs_tk.jkk.tarif_kelas_5", nilai: "1.74", satuan: "PERSEN", kelompok: "BPJS Ketenagakerjaan", label: "JKK — tarif kelas V (sangat tinggi)", jenis: "REGULASI", regulasi: Some("1.74"), sumber: Some("PP 44/2015"), min: Some(0.0), maks: Some(100.0) },
    DefParam { kunci: "bpjs_tk.jkm.persen_perusahaan", nilai: "0.3", satuan: "PERSEN", kelompok: "BPJS Ketenagakerjaan", label: "JKM — iuran perusahaan", jenis: "REGULASI", regulasi: Some("0.3"), sumber: Some("PP 44/2015"), min: Some(0.0), maks: Some(100.0) },
    DefParam { kunci: "bpjs_tk.jp.persen_perusahaan", nilai: "2", satuan: "PERSEN", kelompok: "BPJS Ketenagakerjaan", label: "JP — iuran perusahaan", jenis: "REGULASI", regulasi: Some("2"), sumber: Some("PP 45/2015"), min: Some(0.0), maks: Some(100.0) },
    DefParam { kunci: "bpjs_tk.jp.persen_karyawan", nilai: "1", satuan: "PERSEN", kelompok: "BPJS Ketenagakerjaan", label: "JP — iuran karyawan", jenis: "REGULASI", regulasi: Some("1"), sumber: Some("PP 45/2015"), min: Some(0.0), maks: Some(100.0) },
    DefParam { kunci: "bpjs_tk.jp.plafon_dasar", nilai: "11086300", satuan: "RUPIAH", kelompok: "BPJS Ketenagakerjaan", label: "JP — batas tertinggi upah per bulan", jenis: "REGULASI", regulasi: Some("11086300"), sumber: Some("Pemberitahuan BPJS Ketenagakerjaan B/1226/022026 — berlaku 1 Maret 2026"), min: Some(0.0), maks: None },
    DefParam { kunci: "pajak.biaya_jabatan.persen", nilai: "5", satuan: "PERSEN", kelompok: "Pajak", label: "Biaya jabatan — persen dari bruto", jenis: "REGULASI", regulasi: Some("5"), sumber: Some("PMK 168/2023"), min: Some(0.0), maks: Some(100.0) },
    DefParam { kunci: "pajak.biaya_jabatan.plafon_bulanan", nilai: "500000", satuan: "RUPIAH", kelompok: "Pajak", label: "Biaya jabatan — plafon per bulan", jenis: "REGULASI", regulasi: Some("500000"), sumber: Some("PMK 168/2023"), min: Some(0.0), maks: None },
    DefParam { kunci: "pajak.biaya_jabatan.plafon_tahunan", nilai: "6000000", satuan: "RUPIAH", kelompok: "Pajak", label: "Biaya jabatan — plafon per tahun", jenis: "REGULASI", regulasi: Some("6000000"), sumber: Some("PMK 168/2023"), min: Some(0.0), maks: None },
    DefParam { kunci: "lembur.pengali_1", nilai: "1.5", satuan: "PENGALI", kelompok: "Lembur", label: "Lembur hari kerja — pengali jam pertama", jenis: "REGULASI", regulasi: Some("1.5"), sumber: Some("PP 35/2021 Pasal 31"), min: Some(0.0), maks: Some(10.0) },
    DefParam { kunci: "lembur.pengali_2", nilai: "2", satuan: "PENGALI", kelompok: "Lembur", label: "Lembur hari kerja — pengali jam berikutnya", jenis: "REGULASI", regulasi: Some("2"), sumber: Some("PP 35/2021 Pasal 31"), min: Some(0.0), maks: Some(10.0) },
    DefParam { kunci: "lembur.pengali_libur_1", nilai: "2", satuan: "PENGALI", kelompok: "Lembur", label: "Lembur hari libur — pengali kelompok jam pertama", jenis: "REGULASI", regulasi: Some("2"), sumber: Some("PP 35/2021 Pasal 31"), min: Some(0.0), maks: Some(10.0) },
    DefParam { kunci: "lembur.pengali_libur_2", nilai: "3", satuan: "PENGALI", kelompok: "Lembur", label: "Lembur hari libur — pengali jam berikutnya", jenis: "REGULASI", regulasi: Some("3"), sumber: Some("PP 35/2021 Pasal 31"), min: Some(0.0), maks: Some(10.0) },
    DefParam { kunci: "lembur.pengali_libur_3", nilai: "4", satuan: "PENGALI", kelompok: "Lembur", label: "Lembur hari libur — pengali jam terakhir", jenis: "REGULASI", regulasi: Some("4"), sumber: Some("PP 35/2021 Pasal 31"), min: Some(0.0), maks: Some(10.0) },
    DefParam { kunci: "lembur.pembagi_upah_sejam", nilai: "173", satuan: "PEMBAGI", kelompok: "Lembur", label: "Lembur — pembagi upah sejam (1/173 x upah sebulan)", jenis: "REGULASI", regulasi: Some("173"), sumber: Some("Kepmenakertrans 102/2004"), min: Some(1.0), maks: Some(1000.0) },
    DefParam { kunci: "lembur.dasar_min_persen", nilai: "75", satuan: "PERSEN", kelompok: "Lembur", label: "Lembur — dasar minimum bila tunjangan tetap kecil (% x upah)", jenis: "REGULASI", regulasi: Some("75"), sumber: Some("Kepmenakertrans 102/2004"), min: Some(0.0), maks: Some(100.0) },
    DefParam { kunci: "lembur.maks_jam_hari", nilai: "4", satuan: "JAM", kelompok: "Lembur", label: "Lembur — batas jam per hari (peringatan persetujuan)", jenis: "REGULASI", regulasi: Some("4"), sumber: Some("PP 35/2021 Pasal 26"), min: Some(0.0), maks: Some(24.0) },
    DefParam { kunci: "lembur.maks_jam_minggu", nilai: "18", satuan: "JAM", kelompok: "Lembur", label: "Lembur — batas jam per minggu (peringatan persetujuan)", jenis: "REGULASI", regulasi: Some("18"), sumber: Some("PP 35/2021 Pasal 26"), min: Some(0.0), maks: Some(168.0) },
    DefParam { kunci: "lembur.mode", nilai: "PENGAJUAN", satuan: "MODE", kelompok: "Lembur", label: "Lembur — mode penentuan berlaku: PERINTAH (wajib SPL), PENGAJUAN (pengajuan karyawan), HIBRIDA (keduanya)", jenis: "KEBIJAKAN", regulasi: None, sumber: Some("PP 35/2021 Pasal 28: lembur atas perintah pengusaha & persetujuan pekerja — mode adalah pilihan alur perusahaan"), min: None, maks: None },
    DefParam { kunci: "lembur.minimum_menit", nilai: "0", satuan: "MENIT", kelompok: "Lembur", label: "Lembur — durasi minimum agar dihitung (menit); di bawahnya dibayar 0", jenis: "KEBIJAKAN", regulasi: None, sumber: Some("Kebijakan perusahaan (regulasi tidak mengatur durasi minimum)"), min: Some(0.0), maks: Some(480.0) },
    DefParam { kunci: "lembur.pembulatan_menit", nilai: "1", satuan: "MENIT", kelompok: "Lembur", label: "Lembur — pembulatan durasi dibayar ke bawah ke kelipatan menit ini (1 = tanpa pembulatan)", jenis: "KEBIJAKAN", regulasi: None, sumber: Some("Kebijakan perusahaan (regulasi tidak mengatur pembulatan)"), min: Some(1.0), maks: Some(240.0) },
    DefParam { kunci: "lembur.batas_hari_pengajuan", nilai: "0", satuan: "HARI", kelompok: "Lembur", label: "Lembur — batas hari pengajuan surut (0 = tanpa batas); tanggal lewat lebih dari ini ditolak", jenis: "KEBIJAKAN", regulasi: None, sumber: Some("Kebijakan perusahaan (regulasi tidak mengatur batas pengajuan)"), min: Some(0.0), maks: Some(365.0) },
    DefParam { kunci: "sakit.persen_bulan_1_4", nilai: "100", satuan: "PERSEN", kelompok: "Lainnya", label: "Upah sakit — bulan ke 1-4 (% upah)", jenis: "REGULASI", regulasi: Some("100"), sumber: Some("UU 13/2003 Pasal 93 ayat (3)"), min: Some(0.0), maks: Some(100.0) },
    DefParam { kunci: "sakit.persen_bulan_5_8", nilai: "75", satuan: "PERSEN", kelompok: "Lainnya", label: "Upah sakit — bulan ke 5-8 (% upah)", jenis: "REGULASI", regulasi: Some("75"), sumber: Some("UU 13/2003 Pasal 93 ayat (3)"), min: Some(0.0), maks: Some(100.0) },
    DefParam { kunci: "sakit.persen_bulan_9_12", nilai: "50", satuan: "PERSEN", kelompok: "Lainnya", label: "Upah sakit — bulan ke 9-12 (% upah)", jenis: "REGULASI", regulasi: Some("50"), sumber: Some("UU 13/2003 Pasal 93 ayat (3)"), min: Some(0.0), maks: Some(100.0) },
    DefParam { kunci: "sakit.persen_bulan_13_plus", nilai: "25", satuan: "PERSEN", kelompok: "Lainnya", label: "Upah sakit — bulan ke 13+ sebelum PHK (% upah)", jenis: "REGULASI", regulasi: Some("25"), sumber: Some("UU 13/2003 Pasal 93 ayat (3)"), min: Some(0.0), maks: Some(100.0) },
    DefParam { kunci: "pkwt.kompensasi.pembagi", nilai: "12", satuan: "PEMBAGI", kelompok: "Lainnya", label: "Kompensasi PKWT — pembagi masa kerja (bulan per tahun)", jenis: "REGULASI", regulasi: Some("12"), sumber: Some("PP 35/2021 Pasal 15"), min: Some(1.0), maks: Some(100.0) },
    // Lokasi check-in (migrasi 013): titik kantor + radius. Nilai 0
    // pada radius berarti fitur lokasi MATI (bawaan) — check-in
    // berjalan seperti biasa tanpa penanda lokasi.
    DefParam { kunci: "kantor.lat", nilai: "0", satuan: "KOORDINAT", kelompok: "Lainnya", label: "Lokasi kantor — garis lintang (latitude)", jenis: "KEBIJAKAN", regulasi: None, sumber: Some("Kebijakan perusahaan"), min: Some(-90.0), maks: Some(90.0) },
    DefParam { kunci: "kantor.long", nilai: "0", satuan: "KOORDINAT", kelompok: "Lainnya", label: "Lokasi kantor — garis bujur (longitude)", jenis: "KEBIJAKAN", regulasi: None, sumber: Some("Kebijakan perusahaan"), min: Some(-180.0), maks: Some(180.0) },
    DefParam { kunci: "kantor.radius_meter", nilai: "0", satuan: "METER", kelompok: "Lainnya", label: "Lokasi kantor — radius check-in (meter); 0 = fitur lokasi mati", jenis: "KEBIJAKAN", regulasi: None, sumber: Some("Kebijakan perusahaan"), min: Some(0.0), maks: Some(100000.0) },
    // Absensi online (migrasi 023): foto kamera wajib dilampirkan
    // pada absen masuk/keluar online. Nilai 1 = wajib (bawaan);
    // Admin HR dapat mematikannya (0) untuk perangkat tanpa kamera
    // — absensi online tetap diterima, foto dicatat kosong.
    DefParam { kunci: "absensi.foto_wajib", nilai: "1", satuan: "YA/TIDAK", kelompok: "Lainnya", label: "Absensi online — foto wajib (1 = wajib, 0 = boleh tanpa foto)", jenis: "KEBIJAKAN", regulasi: None, sumber: Some("Kebijakan perusahaan"), min: Some(0.0), maks: Some(1.0) },
];

/// Tabel TER: per kategori, daftar (batas_atas inklusif, tarif %);
/// lapisan terakhir batas_atas None. Batas bawah = batas atas
/// lapisan sebelumnya (lapisan pertama mulai 0).
const TER_A: &[(Option<i64>, f64)] = &[
    (Some(5_400_000), 0.0), (Some(5_650_000), 0.25), (Some(5_950_000), 0.5),
    (Some(6_300_000), 0.75), (Some(6_750_000), 1.0), (Some(7_500_000), 1.25),
    (Some(8_550_000), 1.5), (Some(9_650_000), 1.75), (Some(10_050_000), 2.0),
    (Some(10_350_000), 2.25), (Some(10_700_000), 2.5), (Some(11_050_000), 3.0),
    (Some(11_600_000), 3.5), (Some(12_500_000), 4.0), (Some(13_750_000), 5.0),
    (Some(15_100_000), 6.0), (Some(16_950_000), 7.0), (Some(19_750_000), 8.0),
    (Some(24_150_000), 9.0), (Some(26_450_000), 10.0), (Some(28_000_000), 11.0),
    (Some(30_050_000), 12.0), (Some(32_400_000), 13.0), (Some(35_400_000), 14.0),
    (Some(39_100_000), 15.0), (Some(43_850_000), 16.0), (Some(47_800_000), 17.0),
    (Some(51_400_000), 18.0), (Some(56_300_000), 19.0), (Some(62_200_000), 20.0),
    (Some(68_600_000), 21.0), (Some(77_500_000), 22.0), (Some(89_000_000), 23.0),
    (Some(103_000_000), 24.0), (Some(125_000_000), 25.0), (Some(157_000_000), 26.0),
    (Some(206_000_000), 27.0), (Some(337_000_000), 28.0), (Some(454_000_000), 29.0),
    (Some(550_000_000), 30.0), (Some(695_000_000), 31.0), (Some(910_000_000), 32.0),
    (Some(1_400_000_000), 33.0), (None, 34.0),
];
const TER_B: &[(Option<i64>, f64)] = &[
    (Some(6_200_000), 0.0), (Some(6_500_000), 0.25), (Some(6_850_000), 0.5),
    (Some(7_300_000), 0.75), (Some(9_200_000), 1.0), (Some(10_750_000), 1.5),
    (Some(11_250_000), 2.0), (Some(11_600_000), 2.5), (Some(12_600_000), 3.0),
    (Some(13_600_000), 4.0), (Some(14_950_000), 5.0), (Some(16_400_000), 6.0),
    (Some(18_450_000), 7.0), (Some(21_850_000), 8.0), (Some(26_000_000), 9.0),
    (Some(27_700_000), 10.0), (Some(29_350_000), 11.0), (Some(31_450_000), 12.0),
    (Some(33_950_000), 13.0), (Some(37_100_000), 14.0), (Some(41_100_000), 15.0),
    (Some(45_800_000), 16.0), (Some(49_500_000), 17.0), (Some(53_800_000), 18.0),
    (Some(58_500_000), 19.0), (Some(64_000_000), 20.0), (Some(71_000_000), 21.0),
    (Some(80_000_000), 22.0), (Some(93_000_000), 23.0), (Some(109_000_000), 24.0),
    (Some(129_000_000), 25.0), (Some(163_000_000), 26.0), (Some(211_000_000), 27.0),
    (Some(374_000_000), 28.0), (Some(459_000_000), 29.0), (Some(555_000_000), 30.0),
    (Some(704_000_000), 31.0), (Some(957_000_000), 32.0), (Some(1_405_000_000), 33.0),
    (None, 34.0),
];
const TER_C: &[(Option<i64>, f64)] = &[
    (Some(6_600_000), 0.0), (Some(6_950_000), 0.25), (Some(7_350_000), 0.5),
    (Some(7_800_000), 0.75), (Some(8_850_000), 1.0), (Some(9_800_000), 1.25),
    (Some(10_950_000), 1.5), (Some(11_200_000), 1.75), (Some(12_050_000), 2.0),
    (Some(12_950_000), 3.0), (Some(14_150_000), 4.0), (Some(15_550_000), 5.0),
    (Some(17_050_000), 6.0), (Some(19_500_000), 7.0), (Some(22_700_000), 8.0),
    (Some(26_600_000), 9.0), (Some(28_100_000), 10.0), (Some(30_100_000), 11.0),
    (Some(32_600_000), 12.0), (Some(35_400_000), 13.0), (Some(38_900_000), 14.0),
    (Some(43_000_000), 15.0), (Some(47_400_000), 16.0), (Some(51_200_000), 17.0),
    (Some(55_800_000), 18.0), (Some(60_400_000), 19.0), (Some(66_700_000), 20.0),
    (Some(74_500_000), 21.0), (Some(83_200_000), 22.0), (Some(95_600_000), 23.0),
    (Some(110_000_000), 24.0), (Some(134_000_000), 25.0), (Some(169_000_000), 26.0),
    (Some(221_000_000), 27.0), (Some(390_000_000), 28.0), (Some(463_000_000), 29.0),
    (Some(561_000_000), 30.0), (Some(709_000_000), 31.0), (Some(965_000_000), 32.0),
    (Some(1_419_000_000), 33.0), (None, 34.0),
];

fn sekarang() -> String {
    Local::now().format("%Y-%m-%dT%H:%M:%S").to_string()
}

pub async fn seed_semua(db: DatabaseConnection) -> Result<(), sea_orm::DbErr> {
    seed_parameter(&db).await?;
    seed_referensi_pajak(&db).await?;
    seed_jenis_cuti(&db).await?;
    seed_hari_libur(&db).await?;
    petakan_cuti_lama(&db).await?;
    seed_contoh(&db).await?;
    sesuaikan_status_berjenjang(&db).await?;
    seed_pelengkap(&db).await?;
    seed_pelengkap_jm(&db).await?;
    seed_aturan_lembur(&db).await?;
    Ok(())
}

/// Seed ronde aturan lembur (migrasi 024), idempotent:
/// - 1 perintah lembur (SPL) contoh AKTIF untuk Dewi Lestari
///   (karyawan tertaut akun karyawan@karsa.id) pada tanggal dekat
///   (hari ini + 3), dibuat atas nama akun manajer (Budi, atasan
///   Dewi) — hanya bila belum ada perintah untuk Dewi tanggal itu.
/// - 1 hari libur contoh dengan lembur_berlaku = false: Cuti
///   Bersama Hari Raya Natal 2026-12-24. Diterapkan SATU KALI
///   (penanda), agar perubahan Admin HR sesudahnya tidak ditimpa
///   seed; contoh ini dapat diubah dari halaman Kalender.
async fn seed_aturan_lembur(db: &DatabaseConnection) -> Result<(), sea_orm::DbErr> {
    let karyawan = KaryawanRepository::new(db.clone());
    if let Some(dewi) = ambil_karyawan(&karyawan, "dewi.lestari@karsa.id").await {
        let tanggal = (Local::now().date_naive() + Duration::days(3)).format("%Y-%m-%d").to_string();
        let repo = PerintahLemburRepository::new(db.clone());
        let sudah = repo.list(Some(dewi.id), None).await?.iter().any(|p| p.tanggal == tanggal);
        if !sudah {
            let users = UserRepository::new(db.clone());
            let pembuat = users.find_by_email("manajer@karsa.id").await?;
            repo.create(dewi.id, &tanggal, "17:00", "19:00",
                "Contoh perintah lembur (SPL) untuk testing mode PERINTAH",
                pembuat.as_ref().map(|u| u.id), pembuat.as_ref().map(|u| u.nama.as_str()),
                &sekarang()).await?;
        }
    }
    let penanda = ParameterRepository::new(db.clone());
    if !penanda.penanda_ada("libur_lembur_contoh_v1").await? {
        let kalender_repo = KalenderRepository::new(db.clone());
        if let Some(libur) = kalender_repo.find_libur_tanggal("2026-12-24").await? {
            kalender_repo.set_libur_lembur_berlaku(libur.id, false).await?;
        }
        penanda.penanda_tandai("libur_lembur_contoh_v1", &sekarang()).await?;
    }
    Ok(())
}

/// Seed pelengkap ronde 2026-12-09 (migrasi 013-017), idempotent:
/// - jenis kelamin & wilayah karyawan contoh (hanya bila kosong —
///   perubahan Admin HR tidak ditimpa);
/// - master upah minimum 2026 untuk provinsi karyawan contoh +
///   provinsi besar lain (angka terverifikasi web 9 Des 2026,
///   sumber dicatat di README);
/// - kategori klaim bawaan;
/// - contoh: 2 riwayat karier, 1 SP aktif, 1 klaim disetujui belum
///   masuk payroll + 1 klaim menunggu, 1 kasbon aktif.
/// Baris audit TIDAK dipalsukan: audit_log terisi dari aksi nyata
/// pengguna lewat API setelah aplikasi berjalan.
async fn seed_pelengkap(db: &DatabaseConnection) -> Result<(), sea_orm::DbErr> {
    let krepo = KaryawanRepository::new(db.clone());
    let semua = krepo.list(None, None, None).await?;
    let cari = |email: &str| semua.iter().find(|k| k.email == email).cloned();

    // --- Jenis kelamin & wilayah karyawan contoh ---
    // (email, gender, provinsi, kabupaten_kota)
    let peta: [(&str, &str, &str, Option<&str>); 16] = [
        ("rani.kusuma@karsa.id", "P", "Jambi", None),
        ("budi.santoso@karsa.id", "L", "Jambi", None),
        ("dewi.lestari@karsa.id", "P", "DKI Jakarta", None),
        ("andi.pratama@karsa.id", "L", "Jambi", None),
        ("siti.rahmawati@karsa.id", "P", "Jambi", None),
        ("joko.prasetyo@karsa.id", "L", "Jambi", Some("Kota Jambi")),
        ("fitri.handayani@karsa.id", "P", "Jambi", None),
        ("rizky.firmansyah@karsa.id", "L", "DKI Jakarta", None),
        ("maya.putri@karsa.id", "P", "Jambi", None),
        ("dedi.supriadi@karsa.id", "L", "Jambi", None),
        ("nur.hidayah@karsa.id", "P", "Jambi", None),
        // Eko (Rp5.200.000) sengaja ditempatkan di DKI Jakarta agar
        // berada DI BAWAH UMP DKI 2026 (Rp5.729.876): peringatan
        // upah minimum langsung terlihat saat testing.
        ("eko.purnomo@karsa.id", "L", "DKI Jakarta", None),
        ("ratna.sari@karsa.id", "P", "DKI Jakarta", None),
        ("bambang.sutrisno@karsa.id", "L", "Jambi", None),
        ("lisa.anggraini@karsa.id", "P", "DKI Jakarta", None),
        ("agus.salim@karsa.id", "L", "Jambi", None),
    ];
    for (email, gender, provinsi, kab) in peta {
        if let Some(k) = cari(email) {
            if k.jenis_kelamin.is_none() {
                krepo.set_gender_wilayah(k.id, Some(gender), Some(provinsi), kab).await?;
            }
        }
    }

    // --- Master upah minimum 2026 (terverifikasi; lihat README) ---
    let upah_repo = UpahMinimumRepository::new(db.clone());
    let ump2026: [(&str, Option<&str>, i64); 17] = [
        ("Jambi", None, 3_471_497),
        ("Jambi", Some("Kota Jambi"), 3_868_963),
        ("DKI Jakarta", None, 5_729_876),
        ("Jawa Barat", None, 2_317_601),
        ("Jawa Tengah", None, 2_327_386),
        ("DI Yogyakarta", None, 2_417_495),
        ("Jawa Timur", None, 2_446_880),
        ("Banten", None, 3_100_881),
        ("Bali", None, 3_207_459),
        ("Sumatera Utara", None, 3_228_949),
        ("Sumatera Selatan", None, 3_942_963),
        ("Riau", None, 3_780_495),
        ("Kepulauan Riau", None, 3_879_520),
        ("Kalimantan Timur", None, 3_762_431),
        ("Sulawesi Selatan", None, 3_921_088),
        ("Sulawesi Utara", None, 4_002_630),
        ("Lampung", None, 3_047_734),
    ];
    for (provinsi, kab, nilai) in ump2026 {
        if upah_repo.find_wilayah(provinsi, kab, 2026).await?.is_none() {
            upah_repo.create(provinsi, kab, 2026, nilai, &sekarang()).await?;
        }
    }

    // --- Kategori klaim bawaan ---
    let klaim_repo = KlaimRepository::new(db.clone());
    for nama in ["Transportasi", "Kesehatan", "Peralatan Kerja", "Komunikasi", "Lainnya"] {
        if klaim_repo.find_kategori_nama(nama).await?.is_none() {
            klaim_repo.create_kategori(nama, &sekarang()).await?;
        }
    }

    let today = Local::now().date_naive();
    let fmt = |d: chrono::NaiveDate| d.format("%Y-%m-%d").to_string();
    let karier_repo = KarierRepository::new(db.clone());

    // --- Contoh riwayat karier (2 baris) & SP aktif (1 baris) ---
    if let Some(budi) = cari("budi.santoso@karsa.id") {
        if karier_repo.list_karier(budi.id).await?.is_empty() {
            karier_repo.create_karier(budi.id, &fmt(today - Duration::days(200)), "PROMOSI",
                Some("Senior Developer"), Some(budi.jabatan.as_str()),
                Some("Promosi contoh untuk testing panel riwayat karier"), &sekarang()).await?;
        }
    }
    if let Some(joko) = cari("joko.prasetyo@karsa.id") {
        if karier_repo.list_karier(joko.id).await?.is_empty() {
            karier_repo.create_karier(joko.id, &fmt(today - Duration::days(90)), "PERUBAHAN_GAJI",
                Some("Rp4.500.000"), Some("Rp4.800.000"),
                Some("Penyesuaian gaji contoh untuk testing"), &sekarang()).await?;
        }
    }
    if let Some(dedi) = cari("dedi.supriadi@karsa.id") {
        if karier_repo.list_sp(dedi.id).await?.is_empty() {
            karier_repo.create_sp(dedi.id, "SP1", &fmt(today - Duration::days(20)),
                "Terlambat berulang kali dalam sebulan (contoh untuk testing)",
                &fmt(today + Duration::days(160)), &sekarang()).await?;
        }
    }

    // --- Contoh klaim: 1 Disetujui (belum masuk payroll, tanggal
    // bulan berjalan agar masuk generate periode ini) + 1 menunggu.
    if let Some(dewi) = cari("dewi.lestari@karsa.id") {
        let ada = klaim_repo.list_klaim(Some(dewi.id), None).await?;
        if !ada.iter().any(|k| k.keterangan.as_deref() == Some("CONTOH_KLAIM_DISETUJUI")) {
            if let Some(kat) = klaim_repo.find_kategori_nama("Transportasi").await? {
                let dibuat = klaim_repo.create_klaim(dewi.id, Some(kat.id), &kat.nama,
                    &fmt(today), 250_000, Some("CONTOH_KLAIM_DISETUJUI"),
                    "MENUNGGU_HR", &dewi.nama, &dewi.divisi, &sekarang()).await?;
                klaim_repo.update_status_klaim(dibuat.id, "Disetujui", &sekarang()).await?;
            }
        }
    }
    if let Some(andi) = cari("andi.pratama@karsa.id") {
        let ada = klaim_repo.list_klaim(Some(andi.id), None).await?;
        if !ada.iter().any(|k| k.keterangan.as_deref() == Some("CONTOH_KLAIM_MENUNGGU")) {
            if let Some(kat) = klaim_repo.find_kategori_nama("Kesehatan").await? {
                klaim_repo.create_klaim(andi.id, Some(kat.id), &kat.nama,
                    &fmt(today), 450_000, Some("CONTOH_KLAIM_MENUNGGU"),
                    persetujuan::status_awal(andi.atasan_id), &andi.nama, &andi.divisi, &sekarang()).await?;
            }
        }
    }

    // --- Contoh kasbon aktif dengan cicilan (Siti) ---
    if let Some(siti) = cari("siti.rahmawati@karsa.id") {
        let ada = klaim_repo.list_kasbon(Some(siti.id), None).await?;
        if !ada.iter().any(|k| k.keterangan.as_deref() == Some("CONTOH_KASBON")) {
            klaim_repo.create_kasbon(siti.id, &fmt(today - Duration::days(10)), 1_200_000, 300_000,
                Some("CONTOH_KASBON"), &siti.nama, &siti.divisi, &sekarang()).await?;
        }
    }
    Ok(())
}

async fn seed_parameter(db: &DatabaseConnection) -> Result<(), sea_orm::DbErr> {
    let repo = ParameterRepository::new(db.clone());
    for def in PARAM_BAWAAN {
        if repo.list_versi(def.kunci).await?.is_empty() {
            repo.insert_versi(
                def.kunci, def.nilai, def.satuan, def.kelompok, def.label, def.jenis,
                def.regulasi, def.sumber, def.min, def.maks,
                BERLAKU_AWAL, Some(ALASAN_AWAL), None, Some("Sistem (seed)"), &sekarang(),
            ).await?;
        }
    }
    Ok(())
}

async fn seed_referensi_pajak(db: &DatabaseConnection) -> Result<(), sea_orm::DbErr> {
    let repo = ParameterRepository::new(db.clone());
    if repo.count_ptkp().await? == 0 {
        for (status, nilai, kategori) in [
            ("TK/0", 54_000_000, "A"), ("TK/1", 58_500_000, "A"),
            ("TK/2", 63_000_000, "B"), ("TK/3", 67_500_000, "B"),
            ("K/0", 58_500_000, "A"), ("K/1", 63_000_000, "B"),
            ("K/2", 67_500_000, "B"), ("K/3", 72_000_000, "C"),
        ] {
            repo.insert_ptkp(status, nilai, kategori).await?;
        }
    }
    if repo.count_pasal17().await? == 0 {
        for (bawah, atas, tarif) in [
            (0, Some(60_000_000), 5.0),
            (60_000_000, Some(250_000_000), 15.0),
            (250_000_000, Some(500_000_000), 25.0),
            (500_000_000, Some(5_000_000_000), 30.0),
            (5_000_000_000, None, 35.0),
        ] {
            repo.insert_pasal17(bawah, atas, tarif).await?;
        }
    }
    if repo.count_ter().await? == 0 {
        for (kategori, tabel) in [("A", TER_A), ("B", TER_B), ("C", TER_C)] {
            let mut bawah = 0i64;
            for (atas, tarif) in tabel {
                repo.insert_ter(kategori, bawah, *atas, *tarif).await?;
                if let Some(a) = atas { bawah = *a; }
            }
        }
    }
    Ok(())
}

// ---------- Master jenis cuti (DATA) ----------
struct DefJenis {
    kode: &'static str, nama: &'static str, kuota: Option<f64>,
    satuan: &'static str, berbayar: bool, lampiran: bool,
    kategori_lampiran: Option<&'static str>, gender: Option<&'static str>,
    pengurang_tahunan: bool, urutan: i32,
}

const JENIS_BAWAAN: &[DefJenis] = &[
    DefJenis { kode: "TAHUNAN", nama: "Cuti Tahunan", kuota: Some(12.0), satuan: "HARI_KERJA", berbayar: true, lampiran: false, kategori_lampiran: None, gender: None, pengurang_tahunan: false, urutan: 1 },
    DefJenis { kode: "SAKIT", nama: "Cuti Sakit", kuota: None, satuan: "HARI_KERJA", berbayar: true, lampiran: true, kategori_lampiran: Some("Surat Dokter"), gender: None, pengurang_tahunan: false, urutan: 2 },
    DefJenis { kode: "MELAHIRKAN", nama: "Cuti Melahirkan", kuota: Some(90.0), satuan: "KALENDER", berbayar: true, lampiran: false, kategori_lampiran: None, gender: Some("P"), pengurang_tahunan: false, urutan: 3 },
    // 1,5 bulan keguguran dinyatakan setara 45 hari kalender.
    DefJenis { kode: "KEGUGURAN", nama: "Cuti Keguguran", kuota: Some(45.0), satuan: "KALENDER", berbayar: true, lampiran: true, kategori_lampiran: Some("Surat Dokter"), gender: Some("P"), pengurang_tahunan: false, urutan: 4 },
    DefJenis { kode: "AYAH", nama: "Cuti Ayah (Istri Melahirkan)", kuota: Some(2.0), satuan: "HARI_KERJA", berbayar: true, lampiran: false, kategori_lampiran: None, gender: Some("L"), pengurang_tahunan: false, urutan: 5 },
    // Haid: aturan 2 hari per bulan dinyatakan setara 24 hari per tahun.
    DefJenis { kode: "HAID", nama: "Cuti Haid", kuota: Some(24.0), satuan: "HARI_KERJA", berbayar: true, lampiran: false, kategori_lampiran: None, gender: Some("P"), pengurang_tahunan: false, urutan: 6 },
    DefJenis { kode: "MENIKAH", nama: "Cuti Menikah", kuota: Some(3.0), satuan: "HARI_KERJA", berbayar: true, lampiran: false, kategori_lampiran: None, gender: None, pengurang_tahunan: true, urutan: 7 },
    DefJenis { kode: "MENIKAHKAN_ANAK", nama: "Cuti Menikahkan Anak", kuota: Some(2.0), satuan: "HARI_KERJA", berbayar: true, lampiran: false, kategori_lampiran: None, gender: None, pengurang_tahunan: true, urutan: 8 },
    DefJenis { kode: "KHITAN_ANAK", nama: "Cuti Khitan Anak", kuota: Some(2.0), satuan: "HARI_KERJA", berbayar: true, lampiran: false, kategori_lampiran: None, gender: None, pengurang_tahunan: true, urutan: 9 },
    DefJenis { kode: "BAPTIS_ANAK", nama: "Cuti Baptis Anak", kuota: Some(2.0), satuan: "HARI_KERJA", berbayar: true, lampiran: false, kategori_lampiran: None, gender: None, pengurang_tahunan: true, urutan: 10 },
    DefJenis { kode: "KELUARGA_INTI_MENINGGAL", nama: "Keluarga Inti Meninggal", kuota: Some(2.0), satuan: "HARI_KERJA", berbayar: true, lampiran: false, kategori_lampiran: None, gender: None, pengurang_tahunan: true, urutan: 11 },
    DefJenis { kode: "KELUARGA_SERUMAH_MENINGGAL", nama: "Keluarga Serumah Meninggal", kuota: Some(1.0), satuan: "HARI_KERJA", berbayar: true, lampiran: false, kategori_lampiran: None, gender: None, pengurang_tahunan: true, urutan: 12 },
    DefJenis { kode: "HAJI", nama: "Cuti Haji", kuota: Some(40.0), satuan: "KALENDER", berbayar: true, lampiran: false, kategori_lampiran: None, gender: None, pengurang_tahunan: false, urutan: 13 },
    DefJenis { kode: "IBADAH_LAIN", nama: "Cuti Ibadah Lainnya", kuota: None, satuan: "HARI_KERJA", berbayar: true, lampiran: false, kategori_lampiran: None, gender: None, pengurang_tahunan: false, urutan: 14 },
    DefJenis { kode: "IZIN", nama: "Izin (Tidak Berbayar)", kuota: None, satuan: "HARI_KERJA", berbayar: false, lampiran: false, kategori_lampiran: None, gender: None, pengurang_tahunan: false, urutan: 15 },
    DefJenis { kode: "LAINNYA", nama: "Lainnya", kuota: None, satuan: "HARI_KERJA", berbayar: true, lampiran: false, kategori_lampiran: None, gender: None, pengurang_tahunan: false, urutan: 16 },
];

async fn seed_jenis_cuti(db: &DatabaseConnection) -> Result<(), sea_orm::DbErr> {
    let repo = KalenderRepository::new(db.clone());
    for def in JENIS_BAWAAN {
        if repo.find_jenis_by_kode(def.kode).await?.is_none() {
            repo.insert_jenis(
                def.kode, def.nama, def.kuota, def.satuan, def.berbayar,
                def.lampiran, def.kategori_lampiran, def.gender,
                def.pengurang_tahunan, def.urutan,
            ).await?;
        }
    }
    Ok(())
}

// ---------- Hari libur 2026 (SKB 3 Menteri — data awal) ----------
const LIBUR_2026: &[(&str, &str, &str)] = &[
    ("2026-01-01", "Tahun Baru 2026 Masehi", "NASIONAL"),
    ("2026-01-16", "Isra Mikraj Nabi Muhammad SAW", "NASIONAL"),
    ("2026-02-17", "Tahun Baru Imlek 2577 Kongzili", "NASIONAL"),
    ("2026-03-19", "Hari Suci Nyepi (Tahun Baru Saka 1948)", "NASIONAL"),
    ("2026-03-21", "Idul Fitri 1447 Hijriah", "NASIONAL"),
    ("2026-03-22", "Idul Fitri 1447 Hijriah", "NASIONAL"),
    ("2026-04-03", "Wafat Yesus Kristus", "NASIONAL"),
    ("2026-04-05", "Hari Paskah", "NASIONAL"),
    ("2026-05-01", "Hari Buruh Internasional", "NASIONAL"),
    ("2026-05-14", "Kenaikan Yesus Kristus", "NASIONAL"),
    ("2026-05-27", "Idul Adha 1447 Hijriah", "NASIONAL"),
    ("2026-05-31", "Hari Raya Waisak 2570 BE", "NASIONAL"),
    ("2026-06-01", "Hari Lahir Pancasila", "NASIONAL"),
    ("2026-06-16", "Tahun Baru Islam 1448 Hijriah", "NASIONAL"),
    ("2026-08-17", "Proklamasi Kemerdekaan", "NASIONAL"),
    ("2026-08-25", "Maulid Nabi Muhammad SAW", "NASIONAL"),
    ("2026-12-25", "Hari Raya Natal", "NASIONAL"),
    ("2026-02-16", "Cuti Bersama Tahun Baru Imlek", "CUTI_BERSAMA"),
    ("2026-03-18", "Cuti Bersama Hari Suci Nyepi", "CUTI_BERSAMA"),
    ("2026-03-20", "Cuti Bersama Idul Fitri", "CUTI_BERSAMA"),
    ("2026-03-23", "Cuti Bersama Idul Fitri", "CUTI_BERSAMA"),
    ("2026-03-24", "Cuti Bersama Idul Fitri", "CUTI_BERSAMA"),
    ("2026-05-15", "Cuti Bersama Kenaikan Yesus Kristus", "CUTI_BERSAMA"),
    ("2026-05-28", "Cuti Bersama Idul Adha", "CUTI_BERSAMA"),
    ("2026-12-24", "Cuti Bersama Hari Raya Natal", "CUTI_BERSAMA"),
];

async fn seed_hari_libur(db: &DatabaseConnection) -> Result<(), sea_orm::DbErr> {
    let repo = KalenderRepository::new(db.clone());
    for (tanggal, nama, jenis) in LIBUR_2026 {
        if repo.find_libur_tanggal(tanggal).await?.is_none() {
            repo.create_libur(tanggal, nama, jenis, Some("SKB 3 Menteri — data awal, dapat diubah Admin HR")).await?;
        }
    }
    Ok(())
}

// ---------- Pemetaan cuti lama -> master + konsumsi saldo ----------

/// Klasifikasi teks jenis lama ke kode master.
fn kode_dari_teks(jenis: &str) -> &'static str {
    let j = jenis.to_lowercase();
    if j.contains("tahunan") { "TAHUNAN" }
    else if j.contains("sakit") { "SAKIT" }
    else if j.contains("melahirkan") { "MELAHIRKAN" }
    else if j.contains("keguguran") { "KEGUGURAN" }
    else if j.contains("haid") { "HAID" }
    else if j.contains("haji") { "HAJI" }
    else if j.contains("menikah") && !j.contains("menikahkan") { "MENIKAH" }
    else if j.contains("menikahkan") { "MENIKAHKAN_ANAK" }
    else if j.contains("khitan") { "KHITAN_ANAK" }
    else if j.contains("baptis") { "BAPTIS_ANAK" }
    else if j.contains("meninggal") && j.contains("serumah") { "KELUARGA_SERUMAH_MENINGGAL" }
    else if j.contains("meninggal") { "KELUARGA_INTI_MENINGGAL" }
    else if j.contains("izin") && !j.contains("sakit") { "IZIN" }
    else { "LAINNYA" }
}

async fn petakan_cuti_lama(db: &DatabaseConnection) -> Result<(), sea_orm::DbErr> {
    let kalender_repo = KalenderRepository::new(db.clone());
    let cuti_repo = CutiRepository::new(db.clone());
    let tanggal_libur: Vec<String> = kalender_repo.list_libur(None, true).await?
        .iter().map(|h| h.tanggal.clone()).collect();
    for baris in cuti_repo.list_jenis_null().await? {
        let kode = kode_dari_teks(&baris.jenis);
        if let Some(jenis) = kalender_repo.find_jenis_by_kode(kode).await? {
            let jumlah = kalender::jumlah_hari_pengajuan(&jenis, &baris.tanggal_mulai, &baris.tanggal_selesai, &tanggal_libur);
            cuti_repo.petakan_jenis(baris.id, jenis.id, jumlah).await?;
        }
    }
    // Baris lama yang sudah Disetujui: konsumsi saldonya satu kali
    // (flag saldo_dikonsumsi menjaga idempotensi).
    for baris in cuti_repo.list_disetujui_belum_konsumsi().await? {
        if let Err(e) = kalender::konsumsi_saldo(db, &baris).await {
            eprintln!("[karsa-api] konsumsi saldo cuti lama #{} gagal: {e:?}", baris.id);
        }
    }
    Ok(())
}

// ---------- Data contoh untuk testing user ----------

/// Hanya berjalan bila karyawan SEED bawaan ditemukan (email khas
/// @karsa.id) — database produksi dengan data sendiri tidak disentuh
/// selain referensi umum di atas.
type KaryawanModel = crate::entities::karyawan::Model;

async fn ambil_karyawan(repo: &KaryawanRepository, email: &str) -> Option<KaryawanModel> {
    repo.find_by_email(email).await.ok().flatten()
}

async fn seed_contoh(db: &DatabaseConnection) -> Result<(), sea_orm::DbErr> {
    let karyawan = KaryawanRepository::new(db.clone());
    let Some(rani) = ambil_karyawan(&karyawan, "rani.kusuma@karsa.id").await else { return Ok(()) };
    let budi = ambil_karyawan(&karyawan, "budi.santoso@karsa.id").await;
    let dewi = ambil_karyawan(&karyawan, "dewi.lestari@karsa.id").await;
    let andi = ambil_karyawan(&karyawan, "andi.pratama@karsa.id").await;
    let siti = ambil_karyawan(&karyawan, "siti.rahmawati@karsa.id").await;
    let joko = ambil_karyawan(&karyawan, "joko.prasetyo@karsa.id").await;
    let fitri = ambil_karyawan(&karyawan, "fitri.handayani@karsa.id").await;
    let rizky = ambil_karyawan(&karyawan, "rizky.firmansyah@karsa.id").await;
    let maya = ambil_karyawan(&karyawan, "maya.putri@karsa.id").await;
    let dedi = ambil_karyawan(&karyawan, "dedi.supriadi@karsa.id").await;
    let nur = ambil_karyawan(&karyawan, "nur.hidayah@karsa.id").await;
    let eko = ambil_karyawan(&karyawan, "eko.purnomo@karsa.id").await;
    let ratna = ambil_karyawan(&karyawan, "ratna.sari@karsa.id").await;
    let bambang = ambil_karyawan(&karyawan, "bambang.sutrisno@karsa.id").await;
    let lisa = ambil_karyawan(&karyawan, "lisa.anggraini@karsa.id").await;

    // Atasan langsung contoh (struktur organisasi sederhana):
    // (bawahan, atasan) sebagai pasangan id.
    let id = |k: &Option<KaryawanModel>| k.as_ref().map(|m| m.id);
    let pasangan: [(Option<i32>, Option<i32>); 13] = [
        (id(&budi), Some(rani.id)), (id(&dewi), id(&budi)),
        (id(&andi), id(&bambang)), (id(&siti), id(&nur)),
        (id(&joko), id(&andi)), (id(&fitri), id(&lisa)),
        (id(&rizky), id(&dewi)), (id(&maya), id(&lisa)),
        (id(&dedi), id(&bambang)), (id(&nur), Some(rani.id)),
        (id(&eko), id(&budi)), (id(&ratna), id(&dewi)),
        (id(&lisa), Some(rani.id)),
    ];
    for (bawahan_id, atasan_id) in pasangan {
        if let (Some(b), Some(a)) = (bawahan_id, atasan_id) {
            if b != a { karyawan.set_atasan(b, Some(a)).await?; }
        }
    }

    // Variasi status PTKP contoh. Nur Hidayah (pokok Rp8.000.000,
    // TK/0, tanpa komponen) mereproduksi Contoh 1 dokumen persis.
    let ptkp: [(Option<i32>, &str); 15] = [
        (Some(rani.id), "K/1"), (id(&budi), "K/0"), (id(&dewi), "TK/0"),
        (id(&andi), "K/1"), (id(&siti), "TK/1"), (id(&joko), "TK/0"),
        (id(&fitri), "TK/0"), (id(&rizky), "TK/0"), (id(&maya), "K/1"),
        (id(&dedi), "K/2"), (id(&nur), "TK/0"), (id(&eko), "TK/0"),
        (id(&ratna), "TK/2"), (id(&bambang), "K/2"), (id(&lisa), "K/0"),
    ];
    for (kid, status) in ptkp {
        if let Some(kid) = kid { karyawan.set_status_ptkp(kid, status).await?; }
    }

    // Saldo Cuti Tahunan tahun berjalan untuk karyawan bukan Nonaktif.
    let kalender_repo = KalenderRepository::new(db.clone());
    if let Some(jenis_tahunan) = kalender_repo.find_jenis_by_kode("TAHUNAN").await? {
        let tahun_ini = Local::now().year();
        for k in karyawan.list(None, None, None).await? {
            if k.status != "Nonaktif" {
                let _ = kalender::saldo_atau_buat(db, k.id, &jenis_tahunan, tahun_ini).await;
            }
        }
    }

    seed_kontrak_contoh(db, &rani, dewi.as_ref(), joko.as_ref()).await?;
    seed_lembur_contoh(db, dedi.as_ref(), joko.as_ref()).await?;
    seed_komponen_contoh(db, bambang.as_ref(), budi.as_ref()).await?;
    Ok(())
}

async fn seed_kontrak_contoh(db: &DatabaseConnection, rani: &crate::entities::karyawan::Model, dewi: Option<&crate::entities::karyawan::Model>, joko: Option<&crate::entities::karyawan::Model>) -> Result<(), sea_orm::DbErr> {
    let repo = KontrakRepository::new(db.clone());
    let ada = repo.list(None, None, None).await?;
    let sudah = |nomor: &str| ada.iter().any(|k| k.nomor_kontrak == nomor);
    let today = Local::now().date_naive();
    let fmt = |d: chrono::NaiveDate| d.format("%Y-%m-%d").to_string();
    if let Some(d) = dewi {
        if !sudah("PKWT/2026/001") {
            // Berakhir 14 hari dari seed berjalan -> pengingat H-30 tampil.
            repo.create(d.id, "PKWT", "PKWT/2026/001",
                &fmt(today - Duration::days(160)), Some(&fmt(today + Duration::days(14))),
                None, d.gaji_pokok, &d.jabatan, &d.divisi, &d.nama, None,
                Some("Kontrak contoh untuk testing pengingat berakhir"), &sekarang()).await?;
        }
    }
    if let Some(j) = joko {
        if !sudah("PKWT/2026/002") {
            repo.create(j.id, "PKWT", "PKWT/2026/002",
                &fmt(today - Duration::days(30)), Some(&fmt(today + Duration::days(335))),
                None, j.gaji_pokok, &j.jabatan, &j.divisi, &j.nama, None,
                Some("Kontrak contoh aktif panjang"), &sekarang()).await?;
        }
    }
    if !sudah("PKWTT/2019/001") {
        repo.create(rani.id, "PKWTT", "PKWTT/2019/001",
            &rani.tanggal_masuk, None, Some(3),
            rani.gaji_pokok, &rani.jabatan, &rani.divisi, &rani.nama, None,
            Some("Kontrak contoh karyawan tetap"), &sekarang()).await?;
    }
    Ok(())
}

async fn buat_lembur_contoh(repo: &LemburRepository, db: &DatabaseConnection, k: &crate::entities::karyawan::Model, tanggal: &str, status: &str) -> Result<(), sea_orm::DbErr> {
    let sudah = repo.list(Some(k.id), None, None).await?.iter().any(|l| l.tanggal == tanggal);
    if sudah { return Ok(()); }
    let konteks = svc_parameter::konteks_lembur(db, tanggal).await
        .map_err(|e| sea_orm::DbErr::Custom(format!("{e:?}")))?;
    // Karyawan contoh belum punya tunjangan tetap -> dasar minimum
    // parameter berlaku (75% x pokok).
    let dasar = svc_lembur::dasar_upah_sebulan(k.gaji_pokok, 0, k.gaji_pokok, konteks.dasar_min_persen);
    let jam = svc_lembur::durasi_jam("17:00", "20:00").unwrap_or(3.0);
    let hasil = svc_lembur::hitung_lembur(dasar, jam, "HARI_KERJA", "5_HARI", &konteks);
    let segmen: Vec<(f64, f64, i64)> = hasil.segmen.iter().map(|s| (s.pengali, s.jam, s.jumlah)).collect();
    repo.create(k.id, tanggal, "17:00", "20:00", "HARI_KERJA",
        "Lembur contoh untuk testing", status, hasil.total_jam,
        hasil.upah_sejam, hasil.dasar_upah, hasil.total_upah,
        Some("5_HARI"), &segmen, &k.nama, &k.divisi, &sekarang(),
        None, None, (Some(180), None, Some(180))).await?;
    Ok(())
}

async fn seed_lembur_contoh(db: &DatabaseConnection, dedi: Option<&crate::entities::karyawan::Model>, joko: Option<&crate::entities::karyawan::Model>) -> Result<(), sea_orm::DbErr> {
    let repo = LemburRepository::new(db.clone());
    let today = Local::now().date_naive();
    let fmt = |d: chrono::NaiveDate| d.format("%Y-%m-%d").to_string();
    if let Some(d) = dedi {
        buat_lembur_contoh(&repo, db, d, &fmt(today - Duration::days(7)), "Disetujui").await?;
    }
    if let Some(j) = joko {
        let status = persetujuan::status_awal(j.atasan_id);
        buat_lembur_contoh(&repo, db, j, &fmt(today + Duration::days(1)), status).await?;
    }
    Ok(())
}

async fn seed_komponen_contoh(db: &DatabaseConnection, bambang: Option<&crate::entities::karyawan::Model>, budi: Option<&crate::entities::karyawan::Model>) -> Result<(), sea_orm::DbErr> {
    let repo = KomponenRepository::new(db.clone());
    let komponen = match repo.find_by_nama("Tunjangan Jabatan").await? {
        Some(k) => k,
        None => {
            let input = crate::models::KomponenGajiInput {
                nama: "Tunjangan Jabatan".into(), jenis: "PENGHASILAN".into(), basis: "PERSEN_POKOK".into(),
                nilai_persen: Some(10.0), nilai_nominal: None,
                kena_pajak: Some(true), masuk_dasar_bpjs: Some(true), tetap: Some(true),
                aktif: None,
            };
            repo.create(&input, &sekarang()).await?
        }
    };
    for k in [bambang, budi].into_iter().flatten() {
        if repo.find_penugasan(k.id, komponen.id).await?.is_none() {
            repo.upsert_penugasan(k.id, komponen.id, None, None).await?;
        }
    }
    Ok(())
}

// ---------- Penyesuaian status berjenjang (satu kali) ----------

async fn sesuaikan_status_berjenjang(db: &DatabaseConnection) -> Result<(), sea_orm::DbErr> {
    let repo = ParameterRepository::new(db.clone());
    if repo.penanda_ada("status_berjenjang_v1").await? { return Ok(()); }
    let karyawan = KaryawanRepository::new(db.clone());
    let cuti_repo = CutiRepository::new(db.clone());
    for c in cuti_repo.list(Some(persetujuan::MENUNGGU_HR)).await? {
        if let Some(k) = karyawan.find_by_id(c.karyawan_id).await? {
            if k.atasan_id.is_some() {
                cuti_repo.update_status(c.id, persetujuan::MENUNGGU_ATASAN).await?;
            }
        }
    }
    let perjalanan_repo = PerjalananRepository::new(db.clone());
    for p in perjalanan_repo.list(Some(persetujuan::MENUNGGU_HR), None, None, None).await? {
        if let Some(k) = karyawan.find_by_id(p.karyawan_id).await? {
            if k.atasan_id.is_some() {
                perjalanan_repo.update_status(p.id, persetujuan::MENUNGGU_ATASAN).await?;
            }
        }
    }
    repo.penanda_tandai("status_berjenjang_v1", &sekarang()).await?;
    Ok(())
}

/// Seed pelengkap ronde perluasan 2026-12-09 (migrasi 018-022),
/// idempotent:
/// - referensi pesangon PP 35/2021 (pita masa kerja + alasan PHK);
/// - 2 cabang contoh + pembagian karyawan contoh (hanya bila
///   cabang_id masih kosong);
/// - jadwal THR tahun berjalan (RENCANA) + penerima terhitung;
/// - 1 catatan pesangon contoh (RENCANA), 2 pelatihan contoh
///   (1 sertifikat <= 60 hari kedaluwarsa), 1 permintaan PDP
///   contoh (MENUNGGU).
async fn seed_pelengkap_jm(db: &DatabaseConnection) -> Result<(), sea_orm::DbErr> {
    let today = Local::now().date_naive();
    let fmt = |d: chrono::NaiveDate| d.format("%Y-%m-%d").to_string();
    let krepo = KaryawanRepository::new(db.clone());
    let semua = krepo.list(None, None, None).await?;
    let cari = |email: &str| semua.iter().find(|k| k.email == email).cloned();

    // --- Referensi pesangon PP 35/2021 (DATA, hanya bila kosong) ---
    let prepo = PesangonRepository::new(db.clone());
    if prepo.list_band_pesangon().await?.is_empty() {
        for (min, max, jumlah) in crate::services::pesangon::PITA_PESANGON {
            prepo.insert_band_pesangon(*min, *max, *jumlah).await?;
        }
        for (min, max, jumlah) in crate::services::pesangon::PITA_UPMK {
            prepo.insert_band_upmk(*min, *max, *jumlah).await?;
        }
    }
    if prepo.list_alasan().await?.is_empty() {
        // Ringkasan PP 35/2021 Pasal 41-56 — REFERENSI, wajib
        // verifikasi konsultan hukum sebelum dipakai nyata.
        let alasan: [(&str, &str, f64, f64, &str); 14] = [
            ("EFISIENSI_KERUGIAN", "Efisiensi karena perusahaan mengalami kerugian", 0.5, 1.0, "Pasal 43 ayat (2)"),
            ("EFISIENSI_CEGAH_KERUGIAN", "Efisiensi untuk mencegah kerugian", 1.0, 1.0, "Pasal 43 ayat (1)"),
            ("TUTUP_KERUGIAN", "Perusahaan tutup karena kerugian terus-menerus / force majeure merugi", 0.5, 1.0, "Pasal 44"),
            ("TUTUP_BUKAN_KERUGIAN", "Perusahaan tutup bukan karena kerugian", 1.0, 1.0, "Pasal 44"),
            ("PAILIT", "Perusahaan pailit", 0.5, 1.0, "Pasal 47"),
            ("FORCE_MAJEURE_TUTUP", "Keadaan memaksa (force majeure) dan perusahaan tutup", 0.75, 1.0, "Pasal 45"),
            ("FORCE_MAJEURE", "Keadaan memaksa (force majeure), perusahaan tidak tutup", 1.0, 1.0, "Pasal 45"),
            ("PENGGABUNGAN_KARYAWAN_MENOLAK", "Penggabungan/peleburan/pemisahan — pekerja tidak bersedia melanjutkan", 1.0, 1.0, "Pasal 41"),
            ("PENGGABUNGAN_PERUSAHAAN_MENOLAK", "Penggabungan/peleburan/pemisahan — perusahaan tidak bersedia menerima pekerja", 2.0, 1.0, "Pasal 41"),
            ("SAKIT_BERKEPANJANGAN", "Sakit berkepanjangan / cacat akibat kecelakaan kerja, tidak dapat bekerja setelah 12 bulan", 2.0, 1.0, "Pasal 55"),
            ("PELANGGARAN", "Pelanggaran ketentuan dalam PK/PP/PKB setelah SP1-SP3", 0.5, 1.0, "Pasal 52 ayat (1)"),
            ("PELANGGARAN_BERAT", "Pelanggaran bersifat mendesak (berat)", 0.0, 0.0, "Pasal 52 ayat (2)-(3): hanya UPH + uang pisah"),
            ("PENSIUN", "Pekerja memasuki usia pensiun", 1.75, 1.0, "Pasal 56"),
            ("MENINGGAL", "Pekerja meninggal dunia (dibayarkan kepada ahli waris)", 2.0, 1.0, "Pasal 57"),
        ];
        for (kode, nama, pp, pu, ket) in alasan {
            prepo.insert_alasan(kode, nama, pp, pu, Some(ket)).await?;
        }
    }

    // --- Cabang contoh + pembagian karyawan contoh ---
    let crepo = CabangRepository::new(db.clone());
    let daftar_cabang = crepo.list().await?;
    let pusat = match daftar_cabang.iter().find(|c| c.nama == "Kantor Pusat") {
        Some(c) => c.clone(),
        None => crepo.create("Kantor Pusat", "Jakarta", Some("Jl. Contoh Sudirman No. 1, Jakarta"), &sekarang()).await?,
    };
    let jambi = match daftar_cabang.iter().find(|c| c.nama == "Cabang Jambi") {
        Some(c) => c.clone(),
        None => crepo.create("Cabang Jambi", "Jambi", Some("Jl. Contoh Gatot Subroto No. 2, Jambi"), &sekarang()).await?,
    };
    for k in &semua {
        if k.cabang_id.is_none() {
            let target = match k.provinsi.as_deref() {
                Some("DKI Jakarta") => Some(pusat.id),
                Some("Jambi") => Some(jambi.id),
                _ => None,
            };
            if target.is_some() {
                krepo.set_cabang(k.id, target).await?;
            }
        }
    }

    // --- Jadwal THR tahun berjalan (RENCANA) + penerima ---
    let trepo = ThrRepository::new(db.clone());
    let tahun = today.year();
    if trepo.find_jadwal_tahun(tahun).await?.is_none() {
        let tgl_bayar = format!("{tahun}-03-20");
        let j = trepo.create_jadwal(tahun, &tgl_bayar,
            Some("Contoh jadwal THR Idul Fitri — sesuaikan dengan hari raya & kebijakan perusahaan"), &sekarang()).await?;
        let baris = crate::services::thr::bangun_penerima(db, &tgl_bayar).await
            .map_err(|e| sea_orm::DbErr::Custom(format!("seed THR: {e:?}")))?;
        trepo.ganti_penerima(j.id, &baris).await?;
    }

    // --- Contoh catatan pesangon (RENCANA) untuk Dedi ---
    if let Some(dedi) = cari("dedi.supriadi@karsa.id") {
        let ada = prepo.list(Some(dedi.id)).await?;
        if !ada.iter().any(|p| p.keterangan.as_deref() == Some("CONTOH_PESANGON")) {
            if let Some(alasan) = prepo.find_alasan_kode("TUTUP_BUKAN_KERUGIAN").await? {
                let masuk = chrono::NaiveDate::parse_from_str(&dedi.tanggal_masuk, "%Y-%m-%d").unwrap_or(today);
                let phk = today + Duration::days(30);
                let masa = crate::services::thr::masa_kerja_bulan(masuk, phk);
                let upah = crate::services::thr::upah_sebulan(db, dedi.id, dedi.gaji_pokok).await
                    .map_err(|e| sea_orm::DbErr::Custom(format!("seed pesangon: {e:?}")))?;
                let h = crate::services::pesangon::hitung_pesangon(db, masa, upah, alasan.pengali_pesangon, alasan.pengali_upmk, 0).await
                    .map_err(|e| sea_orm::DbErr::Custom(format!("seed pesangon: {e:?}")))?;
                prepo.create(&h, dedi.id, &dedi.nama, &fmt(phk), &alasan.kode, &alasan.nama,
                    Some("CONTOH_PESANGON"), &sekarang()).await?;
            }
        }
    }

    // --- Contoh pelatihan: Dewi (sertifikat <= 60 hari) & Budi ---
    let lrepo = PelatihanRepository::new(db.clone());
    if let Some(dewi) = cari("dewi.lestari@karsa.id") {
        let ada = lrepo.list(Some(dewi.id)).await?;
        if !ada.iter().any(|p| p.nama_pelatihan == "Sertifikasi Manajemen SDM (CHRP)") {
            lrepo.create(dewi.id, "Sertifikasi Manajemen SDM (CHRP)", "LSP SDM Indonesia",
                &fmt(today - Duration::days(320)), &fmt(today - Duration::days(318)),
                Some("SERT-CONTOH-001"), Some(&fmt(today + Duration::days(45))),
                Some("Contoh sertifikat mendekati kedaluwarsa untuk testing"), &sekarang()).await?;
        }
    }
    if let Some(budi) = cari("budi.santoso@karsa.id") {
        let ada = lrepo.list(Some(budi.id)).await?;
        if !ada.iter().any(|p| p.nama_pelatihan == "Pelatihan Rust & Axum untuk Backend") {
            lrepo.create(budi.id, "Pelatihan Rust & Axum untuk Backend", "Dicoding Indonesia",
                &fmt(today - Duration::days(30)), &fmt(today - Duration::days(26)),
                Some("SERT-CONTOH-002"), Some(&fmt(today + Duration::days(400))),
                Some("Contoh sertifikat masih aktif lama untuk testing"), &sekarang()).await?;
        }
    }

    // --- Contoh permintaan PDP (MENUNGGU) ---
    let drepo = PdpRepository::new(db.clone());
    let ada_pdp = drepo.list(None).await?;
    if !ada_pdp.iter().any(|p| p.subjek_nama == "Contoh Subjek PDP") {
        drepo.create(None, "Contoh Subjek PDP", "AKSES", &fmt(today),
            Some("Contoh permintaan akses data pribadi untuk testing"), &sekarang()).await?;
    }
    Ok(())
}
