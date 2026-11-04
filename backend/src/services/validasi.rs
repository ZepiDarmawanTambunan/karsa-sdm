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
use crate::models::{CutiInput, JamKerjaInput, KandidatInput, KaryawanInput, KinerjaInput, LowonganInput, PerjalananInput, RosterInput};
use chrono::NaiveDate;

pub const PERAN: [&str; 3] = ["Admin HR", "Manajer", "Karyawan"];
pub const TIPE_JAM_KERJA: [&str; 2] = ["TETAP", "SHIFT"];
pub const STATUS_KARYAWAN: [&str; 3] = ["Aktif", "Cuti", "Nonaktif"];
pub const STATUS_CUTI: [&str; 3] = ["Menunggu", "Disetujui", "Ditolak"];
pub const STATUS_PERJALANAN: [&str; 3] = ["Menunggu", "Disetujui", "Ditolak"];
pub const STATUS_PAYROLL: [&str; 2] = ["Proses", "Terbayar"];
pub const STATUS_LOWONGAN: [&str; 2] = ["Aktif", "Ditutup"];
pub const TAHAP_KANDIDAT: [&str; 6] = ["Melamar", "Screening", "Wawancara", "Offering", "Diterima", "Ditolak"];

// ---------- Dokumen (migrasi 005): kategori per pemilik — SATU sumber ----------
pub const PEMILIK_KARYAWAN: &str = "KARYAWAN";
pub const PEMILIK_KANDIDAT: &str = "KANDIDAT";
pub const PEMILIK_CUTI: &str = "CUTI";
pub const PEMILIK_DINAS: &str = "DINAS";
pub const KATEGORI_KARYAWAN: [&str; 11] = ["KTP", "KK", "NPWP", "Ijazah", "Transkrip Nilai", "Foto", "CV", "Kontrak Kerja", "Paklaring", "Sertifikat", "Lainnya"];
pub const KATEGORI_KANDIDAT: [&str; 2] = ["CV", "Lainnya"];
pub const KATEGORI_CUTI: [&str; 2] = ["Surat Dokter", "Bukti Lainnya"];
pub const KATEGORI_DINAS: [&str; 4] = ["Surat Tugas", "Bukti Transport", "Bukti Penginapan", "Lainnya"];
/// Batas ukuran berkas dokumen: 5 MB.
pub const MAKS_UKURAN_DOKUMEN: usize = 5 * 1024 * 1024;

/// Kategori harus sah untuk tipe pemiliknya; selain itu 400.
pub fn validasi_kategori_dokumen(pemilik_tipe: &str, kategori: &str) -> AppResult<()> {
    let daftar: &[&str] = match pemilik_tipe {
        PEMILIK_KARYAWAN => &KATEGORI_KARYAWAN,
        PEMILIK_KANDIDAT => &KATEGORI_KANDIDAT,
        PEMILIK_CUTI => &KATEGORI_CUTI,
        PEMILIK_DINAS => &KATEGORI_DINAS,
        _ => return Err(AppError::bad("tipe pemilik dokumen tidak valid")),
    };
    validasi_enum(kategori, "kategori", daftar)
}

/// Deteksi tipe berkas dari MAGIC BYTES (bukan ekstensi/nama berkas).
/// Mengembalikan (mime, ekstensi kanonik) atau None bila tak dikenal.
pub fn deteksi_tipe(bytes: &[u8]) -> Option<(&'static str, &'static str)> {
    if bytes.starts_with(b"%PDF") {
        Some(("application/pdf", "pdf"))
    } else if bytes.len() >= 3 && bytes[0] == 0xFF && bytes[1] == 0xD8 && bytes[2] == 0xFF {
        Some(("image/jpeg", "jpg"))
    } else if bytes.len() >= 4 && bytes[0] == 0x89 && bytes[1] == 0x50 && bytes[2] == 0x4E && bytes[3] == 0x47 {
        Some(("image/png", "png"))
    } else if bytes.len() >= 4 && bytes[0] == 0xD0 && bytes[1] == 0xCF && bytes[2] == 0x11 && bytes[3] == 0xE0 {
        Some(("application/msword", "doc"))
    } else if bytes.len() >= 4 && &bytes[..4] == b"PK\x03\x04" {
        Some(("application/vnd.openxmlformats-officedocument.wordprocessingml.document", "docx"))
    } else {
        None
    }
}

/// Tipe berkas yang diizinkan per pemilik: KARYAWAN, CUTI & DINAS
/// hanya PDF/JPEG/PNG; KANDIDAT boleh tambahan DOC/DOCX (CV).
pub fn tipe_dokumen_diizinkan(pemilik_tipe: &str, mime: &str) -> bool {
    match mime {
        "application/pdf" | "image/jpeg" | "image/png" => true,
        "application/msword" | "application/vnd.openxmlformats-officedocument.wordprocessingml.document" => pemilik_tipe == PEMILIK_KANDIDAT,
        _ => false,
    }
}

/// Pola SATU untuk semua id pada path: string mentah dari Axum
/// diparse di sini — gagal parse / bukan bilangan / <= 0 → 400
/// "{label} tidak valid" dalam format error tunggal (bukan teks
/// penolakan bawaan Axum untuk Path<i32>).
pub fn parse_id(raw: &str, label: &str) -> AppResult<i32> {
    let v: i64 = raw.trim().parse()
        .map_err(|_| AppError::bad(format!("{label} tidak valid")))?;
    if v <= 0 || v > i32::MAX as i64 {
        return Err(AppError::bad(format!("{label} tidak valid")));
    }
    Ok(v as i32)
}

/// Id numerik dari body JSON: harus bilangan positif (> 0) → 400.
pub fn validasi_id(v: i32, field: &str) -> AppResult<()> {
    if v <= 0 { return Err(AppError::bad(format!("{field} tidak valid"))); }
    Ok(())
}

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
pub fn validasi_status_perjalanan(s: &str) -> AppResult<()> { validasi_enum(s, "status", &STATUS_PERJALANAN) }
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

/// Perjalanan dinas: tujuan & keperluan wajib (batas panjang seperti
/// field teks master lain); tanggal kembali tidak boleh lebih awal
/// dari tanggal berangkat; semua komponen biaya >= 0 (0 sah, mis.
/// transport ditanggung kantor). total_biaya tidak divalidasi di
/// sini karena tidak diterima dari klien — dihitung Service.
pub fn validasi_perjalanan(i: &PerjalananInput) -> AppResult<()> {
    wajib_maks(&i.tujuan, "tujuan", 150)?;
    wajib_maks(&i.keperluan, "keperluan", 500)?;
    let berangkat = validasi_tanggal(&i.tanggal_berangkat, "tanggal_berangkat")?;
    let kembali = validasi_tanggal(&i.tanggal_kembali, "tanggal_kembali")?;
    if kembali < berangkat {
        return Err(AppError::bad("tanggal_kembali tidak boleh lebih awal dari tanggal_berangkat"));
    }
    if i.biaya_transport < 0 { return Err(AppError::bad("biaya_transport tidak boleh negatif")); }
    if i.biaya_penginapan < 0 { return Err(AppError::bad("biaya_penginapan tidak boleh negatif")); }
    if i.uang_harian < 0 { return Err(AppError::bad("uang_harian tidak boleh negatif")); }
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

/// Jam "HH:MM" yang sah: tepat 5 karakter, jam 00-23, menit 00-59.
pub fn validasi_jam(v: &str, field: &str) -> AppResult<()> {
    wajib(v, field)?;
    let v = v.trim();
    let b = v.as_bytes();
    let ok = v.len() == 5 && b[2] == b':'
        && b[..2].iter().all(|c| c.is_ascii_digit())
        && b[3..].iter().all(|c| c.is_ascii_digit())
        && v[..2].parse::<u32>().unwrap_or(99) <= 23
        && v[3..].parse::<u32>().unwrap_or(99) <= 59;
    if !ok { return Err(AppError::bad(format!("{field} harus jam valid berformat HH:MM (00:00-23:59)"))); }
    Ok(())
}

/// Pola jam kerja (TETAP/SHIFT): nama wajib; tipe enum; jam masuk dan
/// jam keluar valid & tidak boleh sama; toleransi 0..=120 menit;
/// hari_kerja (khusus TETAP) = daftar angka ISO weekday 1..=7 yang
/// dipisah koma, mis. "1,2,3,4,5" (Senin-Jumat).
pub fn validasi_jam_kerja(i: &JamKerjaInput) -> AppResult<()> {
    wajib_maks(&i.nama, "nama", 100)?;
    validasi_enum(&i.tipe, "tipe", &TIPE_JAM_KERJA)?;
    validasi_jam(&i.jam_masuk, "jam_masuk")?;
    validasi_jam(&i.jam_keluar, "jam_keluar")?;
    if i.jam_masuk.trim() == i.jam_keluar.trim() {
        return Err(AppError::bad("jam_masuk dan jam_keluar tidak boleh sama"));
    }
    if let Some(t) = i.toleransi_menit {
        if !(0..=120).contains(&t) {
            return Err(AppError::bad("toleransi_menit harus dalam rentang 0-120 menit"));
        }
    }
    if i.tipe == "TETAP" {
        if let Some(hk) = &i.hari_kerja {
            if !hk.trim().is_empty() { validasi_hari_kerja(hk)?; }
        }
    }
    Ok(())
}

pub fn validasi_hari_kerja(v: &str) -> AppResult<()> {
    let mut jumlah = 0;
    for bagian in v.split(',') {
        let d: u32 = bagian.trim().parse()
            .map_err(|_| AppError::bad("hari_kerja harus daftar angka 1-7 (Senin=1 .. Minggu=7) dipisah koma"))?;
        if !(1..=7).contains(&d) {
            return Err(AppError::bad("hari_kerja harus angka 1-7 (Senin=1 .. Minggu=7)"));
        }
        jumlah += 1;
    }
    if jumlah == 0 { return Err(AppError::bad("hari_kerja tidak boleh kosong untuk pola TETAP")); }
    Ok(())
}

/// Roster: tanggal valid; keberadaan karyawan & pola dicek pemanggil
/// lewat Repository (→ 404), keaktifan & tipe pola juga di pemanggil.
pub fn validasi_roster(i: &RosterInput) -> AppResult<()> {
    validasi_tanggal(&i.tanggal, "tanggal")?;
    Ok(())
}

/// Pesan konflik baku untuk email yang sudah terdaftar (→ 409 CONFLICT).
pub fn error_email_duplikat() -> AppError {
    AppError::conflict("email sudah terdaftar untuk karyawan lain; gunakan email yang berbeda")
}

/// Pesan konflik untuk email AKUN login yang sudah dipakai (→ 409).
pub fn error_email_akun_duplikat() -> AppError {
    AppError::conflict("email sudah terdaftar untuk akun lain; gunakan email yang berbeda")
}

/// Pesan konflik untuk tautan karyawan yang sudah dipakai akun lain (→ 409).
pub fn error_tautan_karyawan_duplikat() -> AppError {
    AppError::conflict("karyawan tersebut sudah tertaut ke akun lain; satu karyawan maksimal tertaut ke satu akun")
}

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
