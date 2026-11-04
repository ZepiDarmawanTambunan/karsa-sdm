//! Lapisan VALIDATOR (Service) — semua aturan validasi input tulis
//! terpusat di sini dan dipanggil handler SEBELUM Repository disentuh.
//! Pelanggaran menghasilkan 400 VALIDATION_ERROR dengan pesan Bahasa
//! Indonesia per masalah; konflik keunikan menghasilkan 409 CONFLICT
//! (dicek pemanggil lewat Repository, pesannya dari modul ini).
//!
//! Aturan yang ditegakkan:
//! - field wajib tidak boleh kosong; panjang string wajar per field;
//! - format email valid (satu '@', ada domain bertitik, tanpa spasi);
//! - tanggal ISO (YYYY-MM-DD) valid kalender & tahun masuk akal;
//! - rentang tanggal konsisten (cuti: selesai >= mulai);
//! - angka dalam rentang (gaji_pokok > 0; skor kinerja 0..=100;
//!   lembur >= 0 — lembur diturunkan server, bukan input klien);
//! - enum domain tervalidasi (status karyawan/cuti/payroll/absensi,
//!   tahap kandidat, status lowongan);
//! - periode payroll format YYYY-MM (bulan 01..=12).
use crate::error::{AppError, AppResult};
use crate::models::{CutiInput, KandidatInput, KaryawanInput, KinerjaInput, LowonganInput};
use chrono::NaiveDate;

pub const PERAN: [&str; 3] = ["Admin HR", "Manajer", "Karyawan"];
pub const STATUS_KARYAWAN: [&str; 3] = ["Aktif", "Cuti", "Nonaktif"];
pub const STATUS_CUTI: [&str; 3] = ["Menunggu", "Disetujui", "Ditolak"];
pub const STATUS_PAYROLL: [&str; 2] = ["Proses", "Terbayar"];
pub const STATUS_LOWONGAN: [&str; 2] = ["Aktif", "Ditutup"];
pub const TAHAP_KANDIDAT: [&str; 6] = ["Melamar", "Screening", "Wawancara", "Offering", "Diterima", "Ditolak"];

fn wajib(v: &str, field: &str) -> AppResult<()> {
    if v.trim().is_empty() { return Err(AppError::bad(format!("{field} wajib diisi"))); }
    Ok(())
}
fn maks(v: &str, field: &str, n: usize) -> AppResult<()> {
    if v.chars().count() > n { return Err(AppError::bad(format!("{field} terlalu panjang (maksimal {n} karakter)"))); }
    Ok(())
}
fn wajib_maks(v: &str, field: &str, n: usize) -> AppResult<()> { wajib(v, field)?; maks(v, field, n) }

pub fn validasi_email(v: &str) -> AppResult<()> {
    wajib(v, "email")?;
    let v = v.trim();
    let mut parts = v.split('@');
    let (lokal, domain) = (parts.next().unwrap_or(""), parts.next().unwrap_or(""));
    let valid = parts.next().is_none()
        && !lokal.is_empty()
        && domain.contains('.')
        && !domain.starts_with('.')
        && !domain.ends_with('.')
        && !v.contains(char::is_whitespace);
    if !valid { return Err(AppError::bad("format email tidak valid (contoh yang benar: nama@perusahaan.id)")); }
    maks(v, "email", 255)
}

pub fn validasi_tanggal(v: &str, field: &str) -> AppResult<NaiveDate> {
    wajib(v, field)?;
    let d = NaiveDate::parse_from_str(v.trim(), "%Y-%m-%d")
        .map_err(|_| AppError::bad(format!("{field} harus tanggal valid berformat YYYY-MM-DD")))?;
    let tahun = {
        use chrono::Datelike;
        d.year()
    };
    if !(1950..=2100).contains(&tahun) {
        return Err(AppError::bad(format!("{field} di luar rentang tahun yang masuk akal (1950–2100)")));
    }
    Ok(d)
}

pub fn validasi_periode(v: &str, field: &str) -> AppResult<()> {
    wajib(v, field)?;
    let b = v.as_bytes();
    let ok = v.len() == 7 && b[4] == b'-'
        && b[..4].iter().all(|c| c.is_ascii_digit())
        && b[5..].iter().all(|c| c.is_ascii_digit())
        && (1..=12).contains(&v[5..].parse::<u32>().unwrap_or(0));
    if !ok { return Err(AppError::bad(format!("{field} harus berformat YYYY-MM dengan bulan 01–12"))); }
    Ok(())
}

fn validasi_enum(v: &str, field: &str, daftar: &[&str]) -> AppResult<()> {
    if !daftar.contains(&v) {
        return Err(AppError::bad(format!("{field} tidak valid; pilihan yang sah: {}", daftar.join(", "))));
    }
    Ok(())
}

pub fn validasi_karyawan(i: &KaryawanInput) -> AppResult<()> {
    wajib_maks(&i.nama, "nama", 100)?;
    validasi_email(&i.email)?;
    if let Some(t) = &i.telepon { maks(t, "telepon", 20)?; }
    wajib_maks(&i.divisi, "divisi", 100)?;
    wajib_maks(&i.jabatan, "jabatan", 100)?;
    validasi_tanggal(&i.tanggal_masuk, "tanggal_masuk")?;
    if i.gaji_pokok <= 0 { return Err(AppError::bad("gaji_pokok harus lebih besar dari 0")); }
    if let Some(s) = &i.status { validasi_enum(s, "status", &STATUS_KARYAWAN)?; }
    Ok(())
}

pub fn validasi_status_karyawan(s: &str) -> AppResult<()> { validasi_enum(s, "status", &STATUS_KARYAWAN) }
pub fn validasi_status_cuti(s: &str) -> AppResult<()> { validasi_enum(s, "status", &STATUS_CUTI) }
pub fn validasi_status_payroll(s: &str) -> AppResult<()> { validasi_enum(s, "status", &STATUS_PAYROLL) }

pub fn validasi_cuti(i: &CutiInput) -> AppResult<()> {
    wajib_maks(&i.jenis, "jenis", 100)?;
    let mulai = validasi_tanggal(&i.tanggal_mulai, "tanggal_mulai")?;
    let selesai = validasi_tanggal(&i.tanggal_selesai, "tanggal_selesai")?;
    if selesai < mulai {
        return Err(AppError::bad("tanggal_selesai tidak boleh lebih awal dari tanggal_mulai"));
    }
    if let Some(a) = &i.alasan { maks(a, "alasan", 500)?; }
    Ok(())
}

pub fn validasi_kinerja(i: &KinerjaInput) -> AppResult<()> {
    validasi_periode_atau_bebas(&i.periode)?;
    if !(0..=100).contains(&i.skor) { return Err(AppError::bad("skor kinerja harus dalam rentang 0–100")); }
    if let Some(c) = &i.catatan { maks(c, "catatan", 500)?; }
    Ok(())
}

/// Periode kinerja di UI boleh "2026-Q4" atau "2026-11": wajib terisi,
/// panjang wajar, dan bila berbentuk YYYY-MM maka bulannya harus sah.
fn validasi_periode_atau_bebas(v: &str) -> AppResult<()> {
    wajib_maks(v, "periode", 20)?;
    let b = v.as_bytes();
    if v.len() == 7 && b[4] == b'-' && b[5..].iter().all(|c| c.is_ascii_digit()) {
        validasi_periode(v, "periode")?;
    }
    Ok(())
}

pub fn validasi_generate_payroll(periode: &str) -> AppResult<()> { validasi_periode(periode, "periode") }

pub fn validasi_lowongan(i: &LowonganInput) -> AppResult<()> {
    wajib_maks(&i.posisi, "posisi", 200)?;
    wajib_maks(&i.divisi, "divisi", 100)?;
    if let Some(p) = &i.penempatan { maks(p, "penempatan", 150)?; }
    if let Some(s) = &i.status { validasi_enum(s, "status", &STATUS_LOWONGAN)?; }
    Ok(())
}

pub fn validasi_kandidat(i: &KandidatInput) -> AppResult<()> {
    wajib_maks(&i.nama, "nama", 100)?;
    validasi_email(&i.email)?;
    if let Some(t) = &i.telepon { maks(t, "telepon", 20)?; }
    if let Some(t) = &i.tahap { validasi_enum(t, "tahap", &TAHAP_KANDIDAT)?; }
    Ok(())
}

pub fn validasi_tahap(s: &str) -> AppResult<()> { validasi_enum(s, "tahap", &TAHAP_KANDIDAT) }

pub fn validasi_peran(s: &str) -> AppResult<()> { validasi_enum(s, "peran", &PERAN) }

/// Kata sandi baru (buat akun oleh Admin, reset oleh Admin, ganti sendiri):
/// minimal 8 karakter, maksimal wajar.
pub fn validasi_sandi(s: &str, field: &str) -> AppResult<()> {
    wajib(s, field)?;
    if s.chars().count() < 8 {
        return Err(AppError::bad(format!("{field} minimal 8 karakter")));
    }
    maks(s, field, 200)
}

/// Validasi data akun untuk POST /pengguna & PUT /pengguna/:id
/// (nama, email, peran). Keunikan email & keberadaan tautan dicek
/// pemanggil lewat Repository (→ 409 / 404).
pub fn validasi_akun(nama: &str, email: &str, peran: &str) -> AppResult<()> {
    wajib_maks(nama, "nama", 100)?;
    validasi_email(email)?;
    validasi_peran(peran)
}
