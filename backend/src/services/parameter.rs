//! Service PARAMETER SISTEM berversi (migrasi 007, Rancangan Bab 3).
//!
//! Nilai efektif sebuah kunci pada suatu tanggal = baris aktif
//! dengan berlaku_mulai terbaru yang <= tanggal itu. Perhitungan
//! (payroll/lembur) selalu memakai konteks yang diselesaikan untuk
//! TANGGAL AKHIR PERIODE perhitungan, dan konteks itu disimpan
//! sebagai snapshot JSON di baris payroll — perubahan parameter
//! sesudahnya tidak mengubah slip lama.
use crate::error::{AppError, AppResult};
use crate::entities::parameter_sistem::Model as ParameterModel;
use crate::repositories::ParameterRepository;
use sea_orm::DatabaseConnection;
use serde_json::{json, Map, Value};

/// Baris versi yang efektif pada tanggal acuan (YYYY-MM-DD).
pub async fn baris_efektif(db: &DatabaseConnection, kunci: &str, tanggal: &str) -> AppResult<Option<ParameterModel>> {
    let repo = ParameterRepository::new(db.clone());
    let versi = repo.list_versi(kunci).await?;
    Ok(versi.into_iter().find(|v| v.aktif && v.berlaku_mulai.as_str() <= tanggal))
}

/// Nilai angka efektif; error bila kunci belum dikenal/belum berlaku.
pub async fn nilai_f64(db: &DatabaseConnection, kunci: &str, tanggal: &str) -> AppResult<f64> {
    let baris = baris_efektif(db, kunci, tanggal).await?
        .ok_or_else(|| AppError::bad(format!("parameter {kunci} belum diatur")))?;
    baris.nilai.trim().parse::<f64>()
        .map_err(|_| AppError::bad(format!("nilai parameter {kunci} bukan angka yang sah")))
}

/// Nilai teks efektif (untuk parameter non-angka seperti kelas).
pub async fn nilai_teks(db: &DatabaseConnection, kunci: &str, tanggal: &str) -> AppResult<String> {
    let baris = baris_efektif(db, kunci, tanggal).await?
        .ok_or_else(|| AppError::bad(format!("parameter {kunci} belum diatur")))?;
    Ok(baris.nilai.clone())
}

/// Konteks parameter untuk perhitungan PAYROLL satu periode.
#[derive(Debug, Clone)]
pub struct KonteksPayroll {
    pub kes_perusahaan: f64,
    pub kes_karyawan: f64,
    pub kes_plafon: i64,
    pub jht_perusahaan: f64,
    pub jht_karyawan: f64,
    /// Tarif JKK per kelas risiko 1..=5 (indeks 0 = kelas I).
    pub jkk_tarif_kelas: [f64; 5],
    pub jkk_kelas_perusahaan: i32,
    pub jkm_perusahaan: f64,
    pub jp_perusahaan: f64,
    pub jp_karyawan: f64,
    pub jp_plafon: i64,
    pub biaya_jabatan_persen: f64,
    pub biaya_jabatan_plafon_bulanan: i64,
    pub biaya_jabatan_plafon_tahunan: i64,
    /// Snapshot JSON {kunci: {nilai, berlaku_mulai}} untuk disimpan
    /// di baris payroll sebagai bukti versi yang dipakai.
    pub snapshot_json: String,
}

impl KonteksPayroll {
    /// Tarif JKK untuk kelas risiko tertentu (1..=5; di luar itu
    /// kembali ke kelas perusahaan).
    pub fn tarif_jkk(&self, kelas: i32) -> f64 {
        let idx = if (1..=5).contains(&kelas) { kelas } else { self.jkk_kelas_perusahaan };
        self.jkk_tarif_kelas[(idx.clamp(1, 5) - 1) as usize]
    }
}

/// Konteks parameter untuk perhitungan LEMBUR.
#[derive(Debug, Clone)]
pub struct KonteksLembur {
    pub pengali_1: f64,
    pub pengali_2: f64,
    pub pengali_libur_1: f64,
    pub pengali_libur_2: f64,
    pub pengali_libur_3: f64,
    pub pembagi: f64,
    pub dasar_min_persen: f64,
    pub maks_jam_hari: f64,
    pub maks_jam_minggu: f64,
    /// Aturan lembur (migrasi 024): mode penentuan keberlakuan
    /// lembur perusahaan — PERINTAH | PENGAJUAN | HIBRIDA.
    pub mode: String,
    /// Durasi minimum (menit) agar lembur dihitung; di bawahnya 0.
    pub minimum_menit: i32,
    /// Pembulatan durasi dibayar ke BAWAH ke kelipatan menit ini
    /// (1 = tanpa pembulatan berarti).
    pub pembulatan_menit: i32,
    /// Batas hari pengajuan surut (0 = tanpa batas): pengajuan
    /// untuk tanggal yang sudah lewat lebih dari sekian hari
    /// ditolak.
    pub batas_hari_pengajuan: i32,
}

async fn ambil_snapshot(db: &DatabaseConnection, kunci: &str, tanggal: &str, snap: &mut Map<String, Value>) -> AppResult<f64> {
    let baris = baris_efektif(db, kunci, tanggal).await?
        .ok_or_else(|| AppError::bad(format!("parameter {kunci} belum diatur")))?;
    snap.insert(kunci.to_string(), json!({ "nilai": baris.nilai, "berlaku_mulai": baris.berlaku_mulai }));
    baris.nilai.trim().parse::<f64>()
        .map_err(|_| AppError::bad(format!("nilai parameter {kunci} bukan angka yang sah")))
}

/// Selesaikan seluruh konteks payroll yang berlaku pada tanggal
/// (dipakai tanggal akhir periode payroll).
pub async fn konteks_payroll(db: &DatabaseConnection, tanggal: &str) -> AppResult<KonteksPayroll> {
    let mut snap = Map::new();
    let kes_perusahaan = ambil_snapshot(db, "bpjs_kes.persen_perusahaan", tanggal, &mut snap).await?;
    let kes_karyawan = ambil_snapshot(db, "bpjs_kes.persen_karyawan", tanggal, &mut snap).await?;
    let kes_plafon = ambil_snapshot(db, "bpjs_kes.plafon_dasar", tanggal, &mut snap).await? as i64;
    let jht_perusahaan = ambil_snapshot(db, "bpjs_tk.jht.persen_perusahaan", tanggal, &mut snap).await?;
    let jht_karyawan = ambil_snapshot(db, "bpjs_tk.jht.persen_karyawan", tanggal, &mut snap).await?;
    let mut jkk_tarif_kelas = [0.0f64; 5];
    for (i, tarif) in jkk_tarif_kelas.iter_mut().enumerate() {
        *tarif = ambil_snapshot(db, &format!("bpjs_tk.jkk.tarif_kelas_{}", i + 1), tanggal, &mut snap).await?;
    }
    let jkk_kelas_perusahaan = ambil_snapshot(db, "bpjs_tk.jkk.kelas_perusahaan", tanggal, &mut snap).await? as i32;
    let jkm_perusahaan = ambil_snapshot(db, "bpjs_tk.jkm.persen_perusahaan", tanggal, &mut snap).await?;
    let jp_perusahaan = ambil_snapshot(db, "bpjs_tk.jp.persen_perusahaan", tanggal, &mut snap).await?;
    let jp_karyawan = ambil_snapshot(db, "bpjs_tk.jp.persen_karyawan", tanggal, &mut snap).await?;
    let jp_plafon = ambil_snapshot(db, "bpjs_tk.jp.plafon_dasar", tanggal, &mut snap).await? as i64;
    let biaya_jabatan_persen = ambil_snapshot(db, "pajak.biaya_jabatan.persen", tanggal, &mut snap).await?;
    let biaya_jabatan_plafon_bulanan = ambil_snapshot(db, "pajak.biaya_jabatan.plafon_bulanan", tanggal, &mut snap).await? as i64;
    let biaya_jabatan_plafon_tahunan = ambil_snapshot(db, "pajak.biaya_jabatan.plafon_tahunan", tanggal, &mut snap).await? as i64;
    Ok(KonteksPayroll {
        kes_perusahaan, kes_karyawan, kes_plafon,
        jht_perusahaan, jht_karyawan, jkk_tarif_kelas, jkk_kelas_perusahaan,
        jkm_perusahaan, jp_perusahaan, jp_karyawan, jp_plafon,
        biaya_jabatan_persen, biaya_jabatan_plafon_bulanan, biaya_jabatan_plafon_tahunan,
        snapshot_json: Value::Object(snap).to_string(),
    })
}

/// Selesaikan konteks lembur yang berlaku pada tanggal pengajuan.
pub async fn konteks_lembur(db: &DatabaseConnection, tanggal: &str) -> AppResult<KonteksLembur> {
    Ok(KonteksLembur {
        pengali_1: nilai_f64(db, "lembur.pengali_1", tanggal).await?,
        pengali_2: nilai_f64(db, "lembur.pengali_2", tanggal).await?,
        pengali_libur_1: nilai_f64(db, "lembur.pengali_libur_1", tanggal).await?,
        pengali_libur_2: nilai_f64(db, "lembur.pengali_libur_2", tanggal).await?,
        pengali_libur_3: nilai_f64(db, "lembur.pengali_libur_3", tanggal).await?,
        pembagi: nilai_f64(db, "lembur.pembagi_upah_sejam", tanggal).await?,
        dasar_min_persen: nilai_f64(db, "lembur.dasar_min_persen", tanggal).await?,
        maks_jam_hari: nilai_f64(db, "lembur.maks_jam_hari", tanggal).await?,
        maks_jam_minggu: nilai_f64(db, "lembur.maks_jam_minggu", tanggal).await?,
        mode: nilai_teks(db, "lembur.mode", tanggal).await.unwrap_or_else(|_| "PENGAJUAN".to_string()),
        minimum_menit: nilai_f64(db, "lembur.minimum_menit", tanggal).await.unwrap_or(0.0) as i32,
        pembulatan_menit: (nilai_f64(db, "lembur.pembulatan_menit", tanggal).await.unwrap_or(1.0) as i32).max(1),
        batas_hari_pengajuan: nilai_f64(db, "lembur.batas_hari_pengajuan", tanggal).await.unwrap_or(0.0) as i32,
    })
}

/// Apakah nilai efektif menyimpang dari nilai regulasi (hanya untuk
/// parameter berjenis REGULASI yang punya nilai_regulasi)?
pub fn menyimpang(baris: &ParameterModel) -> bool {
    if baris.jenis != "REGULASI" { return false; }
    match &baris.nilai_regulasi {
        Some(reg) => baris.nilai.trim() != reg.trim(),
        None => false,
    }
}
