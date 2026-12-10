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
// Status TERSIMPAN pengajuan sejak persetujuan berjenjang (migrasi
// 012): dua status menunggu berkode + status akhir yang sama seperti
// sebelumnya. "Menunggu" adalah nilai lama pra-migrasi (toleransi
// baca; migrasi 012 memetakan semuanya). Klien tidak pernah mengirim
// status tersimpan — klien mengirim AKSI (AKSI_PENGAJUAN).
pub const STATUS_CUTI: [&str; 6] = ["MENUNGGU_ATASAN", "MENUNGGU_HR", "Disetujui", "Ditolak", "Dibatalkan", "Menunggu"];
pub const STATUS_PERJALANAN: [&str; 6] = ["MENUNGGU_ATASAN", "MENUNGGU_HR", "Disetujui", "Ditolak", "Dibatalkan", "Menunggu"];
pub const STATUS_LEMBUR: [&str; 5] = ["MENUNGGU_ATASAN", "MENUNGGU_HR", "Disetujui", "Ditolak", "Dibatalkan"];
pub const AKSI_PENGAJUAN: [&str; 3] = ["Disetujui", "Ditolak", "Dibatalkan"];
pub const STATUS_PTKP: [&str; 8] = ["TK/0", "TK/1", "TK/2", "TK/3", "K/0", "K/1", "K/2", "K/3"];
pub const JENIS_LEMBUR: [&str; 2] = ["HARI_KERJA", "HARI_LIBUR"];
pub const JENIS_HARI_LIBUR: [&str; 3] = ["NASIONAL", "CUTI_BERSAMA", "KHUSUS"];
pub const JENIS_KONTRAK: [&str; 2] = ["PKWT", "PKWTT"];
pub const STATUS_KONTRAK: [&str; 4] = ["Berjalan", "Berakhir", "Diperpanjang", "Dikonversi"];
pub const JENIS_KOMPONEN: [&str; 2] = ["PENGHASILAN", "POTONGAN"];
pub const BASIS_KOMPONEN: [&str; 5] = ["NOMINAL", "PERSEN_POKOK", "PERSEN_BRUTO", "MANUAL", "OTOMATIS"];
pub const JENIS_KELAMIN: [&str; 2] = ["L", "P"];
pub const JENIS_KARIER: [&str; 6] = ["MUTASI", "PROMOSI", "DEMOSI", "PERUBAHAN_JABATAN", "PERUBAHAN_GAJI", "LAINNYA"];
pub const TINGKAT_SP: [&str; 3] = ["SP1", "SP2", "SP3"];
pub const STATUS_SP: [&str; 3] = ["AKTIF", "DICABUT", "DIARSIPKAN"];
pub const STATUS_KLAIM: [&str; 5] = ["MENUNGGU_ATASAN", "MENUNGGU_HR", "Disetujui", "Ditolak", "Dibatalkan"];
pub const STATUS_KASBON: [&str; 3] = ["AKTIF", "LUNAS", "DIBATALKAN"];
pub const STATUS_PAYROLL: [&str; 2] = ["Proses", "Terbayar"];
pub const STATUS_LOWONGAN: [&str; 2] = ["Aktif", "Ditutup"];
pub const TAHAP_KANDIDAT: [&str; 6] = ["Melamar", "Screening", "Wawancara", "Offering", "Diterima", "Ditolak"];

// ---------- Dokumen (migrasi 005): kategori per pemilik — SATU sumber ----------
pub const PEMILIK_KARYAWAN: &str = "KARYAWAN";
pub const PEMILIK_KANDIDAT: &str = "KANDIDAT";
pub const PEMILIK_CUTI: &str = "CUTI";
pub const PEMILIK_DINAS: &str = "DINAS";
pub const PEMILIK_KLAIM: &str = "KLAIM";
pub const KATEGORI_KARYAWAN: [&str; 11] = ["KTP", "KK", "NPWP", "Ijazah", "Transkrip Nilai", "Foto", "CV", "Kontrak Kerja", "Paklaring", "Sertifikat", "Lainnya"];
pub const KATEGORI_KANDIDAT: [&str; 2] = ["CV", "Lainnya"];
pub const KATEGORI_CUTI: [&str; 2] = ["Surat Dokter", "Bukti Lainnya"];
pub const KATEGORI_DINAS: [&str; 4] = ["Surat Tugas", "Bukti Transport", "Bukti Penginapan", "Lainnya"];
/// Kategori lampiran klaim reimbursement (migrasi 016).
pub const KATEGORI_KLAIM: [&str; 2] = ["Bukti Klaim", "Lainnya"];
/// Pemilik dokumen pelatihan (migrasi 021): sertifikat pelatihan.
pub const PEMILIK_PELATIHAN: &str = "PELATIHAN";
pub const KATEGORI_PELATIHAN: [&str; 2] = ["Sertifikat", "Lainnya"];
/// Jenis & status permintaan hak subjek data UU PDP (migrasi 022).
pub const JENIS_PDP: [&str; 4] = ["AKSES", "PERBAIKAN", "PENGHAPUSAN", "KEBERATAN"];
pub const STATUS_PDP: [&str; 4] = ["MENUNGGU", "DIPROSES", "SELESAI", "DITOLAK"];
/// Status jadwal THR & catatan pesangon (migrasi 019/020).
pub const STATUS_TERBAYAR: [&str; 2] = ["RENCANA", "TERBAYAR"];
/// Batas ukuran berkas dokumen: 5 MB.
pub const MAKS_UKURAN_DOKUMEN: usize = 5 * 1024 * 1024;

/// Kategori harus sah untuk tipe pemiliknya; selain itu 400.
pub fn validasi_kategori_dokumen(pemilik_tipe: &str, kategori: &str) -> AppResult<()> {
    let daftar: &[&str] = match pemilik_tipe {
        PEMILIK_KARYAWAN => &KATEGORI_KARYAWAN,
        PEMILIK_KANDIDAT => &KATEGORI_KANDIDAT,
        PEMILIK_CUTI => &KATEGORI_CUTI,
        PEMILIK_DINAS => &KATEGORI_DINAS,
        PEMILIK_KLAIM => &KATEGORI_KLAIM,
        PEMILIK_PELATIHAN => &KATEGORI_PELATIHAN,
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
    // Kolom payroll resmi (migrasi 008) & atasan (migrasi 012).
    if let Some(s) = &i.status_ptkp { validasi_enum(s, "status_ptkp", &STATUS_PTKP)?; }
    if let Some(n) = &i.npwp { maks(n, "npwp", 32)?; }
    if let Some(k) = i.kelas_risiko_jkk {
        if !(1..=5).contains(&k) { return Err(AppError::bad("kelas_risiko_jkk harus 1-5 (kelas risiko JKK)")); }
    }
    if let Some(b) = &i.nama_bank { maks(b, "nama_bank", 100)?; }
    if let Some(r) = &i.rekening_bank { maks(r, "rekening_bank", 32)?; }
    if let Some(a) = i.atasan_id { validasi_id(a, "atasan_id")?; }
    // Jenis kelamin & wilayah (migrasi 013).
    if let Some(j) = &i.jenis_kelamin {
        if !j.trim().is_empty() { validasi_enum(j, "jenis_kelamin", &JENIS_KELAMIN)?; }
    }
    if let Some(p) = &i.provinsi { maks(p, "provinsi", 100)?; }
    if let Some(k) = &i.kabupaten_kota { maks(k, "kabupaten_kota", 100)?; }
    Ok(())
}

pub fn validasi_status_ptkp(s: &str) -> AppResult<()> { validasi_enum(s, "status_ptkp", &STATUS_PTKP) }
pub fn validasi_status_lembur(s: &str) -> AppResult<()> { validasi_enum(s, "status", &STATUS_LEMBUR) }
pub fn validasi_status_kontrak(s: &str) -> AppResult<()> { validasi_enum(s, "status", &STATUS_KONTRAK) }
pub fn validasi_jenis_kontrak(s: &str) -> AppResult<()> { validasi_enum(s, "jenis", &JENIS_KONTRAK) }
pub fn validasi_aksi_pengajuan(s: &str) -> AppResult<()> { validasi_enum(s, "status", &AKSI_PENGAJUAN) }

/// Ubah parameter (PUT /parameter/:kunci): nilai wajib berupa angka
/// (persen/rupiah/kelas/pengali), alasan perubahan WAJIB dicatat,
/// berlaku_mulai bila diisi harus tanggal sah.
pub fn validasi_parameter_update(nilai: &str, berlaku_mulai: &Option<String>, alasan: &str) -> AppResult<f64> {
    wajib(nilai, "nilai")?;
    let v: f64 = nilai.trim().parse()
        .map_err(|_| AppError::bad("nilai parameter harus berupa angka"))?;
    if !v.is_finite() { return Err(AppError::bad("nilai parameter harus berupa angka")); }
    wajib_maks(alasan, "alasan", 255)?;
    if let Some(b) = berlaku_mulai { validasi_tanggal(b, "berlaku_mulai")?; }
    Ok(v)
}

/// Definisi komponen gaji: nama wajib; jenis & basis enum; nilai
/// bawaan sesuai basis (NOMINAL memakai nominal, PERSEN_* memakai
/// persen, MANUAL/OTOMATIS boleh tanpa nilai bawaan).
pub fn validasi_komponen(i: &crate::models::KomponenGajiInput) -> AppResult<()> {
    wajib_maks(&i.nama, "nama", 150)?;
    validasi_enum(&i.jenis, "jenis", &JENIS_KOMPONEN)?;
    validasi_enum(&i.basis, "basis", &BASIS_KOMPONEN)?;
    if let Some(p) = i.nilai_persen {
        if !(0.0..=1000.0).contains(&p) { return Err(AppError::bad("nilai_persen harus dalam rentang 0-1000")); }
    }
    if let Some(n) = i.nilai_nominal {
        if n < 0 { return Err(AppError::bad("nilai_nominal tidak boleh negatif")); }
    }
    match i.basis.as_str() {
        "NOMINAL" if i.nilai_nominal.is_none() => {
            return Err(AppError::bad("komponen berbasis NOMINAL wajib punya nilai_nominal"));
        }
        "PERSEN_POKOK" | "PERSEN_BRUTO" if i.nilai_persen.is_none() => {
            return Err(AppError::bad("komponen berbasis persen wajib punya nilai_persen"));
        }
        _ => {}
    }
    Ok(())
}

/// Penugasan komponen: override bila diisi harus dalam rentang wajar.
pub fn validasi_penugasan(i: &crate::models::PenugasanKomponenInput) -> AppResult<()> {
    validasi_id(i.komponen_id, "komponen_id")?;
    if let Some(p) = i.nilai_persen_override {
        if !(0.0..=1000.0).contains(&p) { return Err(AppError::bad("nilai_persen_override harus dalam rentang 0-1000")); }
    }
    if let Some(n) = i.nilai_nominal_override {
        if n < 0 { return Err(AppError::bad("nilai_nominal_override tidak boleh negatif")); }
    }
    Ok(())
}

/// Pengajuan lembur: tanggal & jam sah; jam selesai tidak boleh sama
/// dengan jam mulai (durasi 0); jenis enum. Durasi lintas tengah
/// malam sah (jam selesai lebih kecil = lewat tengah malam).
pub fn validasi_lembur(i: &crate::models::LemburInput) -> AppResult<()> {
    validasi_id(i.karyawan_id, "karyawan_id")?;
    validasi_tanggal(&i.tanggal, "tanggal")?;
    validasi_jam(&i.jam_mulai, "jam_mulai")?;
    validasi_jam(&i.jam_selesai, "jam_selesai")?;
    if i.jam_mulai.trim() == i.jam_selesai.trim() {
        return Err(AppError::bad("jam_selesai tidak boleh sama dengan jam_mulai (durasi lembur 0)"));
    }
    validasi_enum(&i.jenis, "jenis", &JENIS_LEMBUR)?;
    if let Some(a) = &i.alasan { maks(a, "alasan", 255)?; }
    // Aturan lembur (migrasi 024): perintah tertaut & realisasi.
    if let Some(p) = i.perintah_id { validasi_id(p, "perintah_id")?; }
    match (&i.realisasi_mulai, &i.realisasi_selesai) {
        (Some(m), Some(s)) => {
            validasi_jam(m, "realisasi_mulai")?;
            validasi_jam(s, "realisasi_selesai")?;
            if m.trim() == s.trim() {
                return Err(AppError::bad("realisasi_selesai tidak boleh sama dengan realisasi_mulai (durasi realisasi 0)"));
            }
        }
        (None, None) => {}
        _ => return Err(AppError::bad("realisasi_mulai dan realisasi_selesai harus diisi berpasangan")),
    }
    Ok(())
}

/// Perintah lembur (SPL): karyawan, tanggal & jam rencana sah;
/// jam selesai tidak boleh sama dengan jam mulai.
pub fn validasi_perintah_lembur(i: &crate::models::PerintahLemburInput) -> AppResult<()> {
    validasi_id(i.karyawan_id, "karyawan_id")?;
    validasi_tanggal(&i.tanggal, "tanggal")?;
    validasi_jam(&i.jam_mulai, "jam_mulai")?;
    validasi_jam(&i.jam_selesai, "jam_selesai")?;
    if i.jam_mulai.trim() == i.jam_selesai.trim() {
        return Err(AppError::bad("jam_selesai tidak boleh sama dengan jam_mulai (durasi perintah 0)"));
    }
    if let Some(t) = &i.tugas { maks(t, "tugas", 500)?; }
    Ok(())
}

/// Isi realisasi lembur: pasangan jam sah dan tidak nol durasi.
pub fn validasi_realisasi(i: &crate::models::RealisasiInput) -> AppResult<()> {
    validasi_jam(&i.realisasi_mulai, "realisasi_mulai")?;
    validasi_jam(&i.realisasi_selesai, "realisasi_selesai")?;
    if i.realisasi_mulai.trim() == i.realisasi_selesai.trim() {
        return Err(AppError::bad("realisasi_selesai tidak boleh sama dengan realisasi_mulai (durasi realisasi 0)"));
    }
    Ok(())
}

/// Jam realisasi lembur yang dikonfirmasi penyetuju: > 0 dan <= 24.
pub fn validasi_jam_realisasi(jam: f64) -> AppResult<()> {
    if !(jam > 0.0 && jam <= 24.0) {
        return Err(AppError::bad("jam_realisasi harus lebih besar dari 0 dan maksimal 24 jam"));
    }
    Ok(())
}

/// Hari libur kalender: tanggal sah, nama wajib, jenis enum.
pub fn validasi_hari_libur(i: &crate::models::HariLiburInput) -> AppResult<()> {
    validasi_tanggal(&i.tanggal, "tanggal")?;
    wajib_maks(&i.nama, "nama", 200)?;
    validasi_enum(&i.jenis, "jenis", &JENIS_HARI_LIBUR)?;
    if let Some(s) = &i.sumber { maks(s, "sumber", 255)?; }
    Ok(())
}

/// Kontrak kerja: jenis enum; nomor wajib; PKWT WAJIB tanggal
/// selesai (kontrak waktu tertentu); PKWTT tanggal selesai opsional;
/// masa percobaan hanya PKWTT dan maksimal 3 bulan (UU
/// Ketenagakerjaan — lebih dari itu tidak sah, jadi ditolak 400).
pub fn validasi_kontrak(i: &crate::models::KontrakInput) -> AppResult<()> {
    validasi_id(i.karyawan_id, "karyawan_id")?;
    validasi_enum(&i.jenis, "jenis", &JENIS_KONTRAK)?;
    wajib_maks(&i.nomor_kontrak, "nomor_kontrak", 64)?;
    let mulai = validasi_tanggal(&i.tanggal_mulai, "tanggal_mulai")?;
    match (&i.tanggal_selesai, i.jenis.as_str()) {
        (Some(s), _) => {
            let selesai = validasi_tanggal(s, "tanggal_selesai")?;
            if selesai < mulai {
                return Err(AppError::bad("tanggal_selesai tidak boleh lebih awal dari tanggal_mulai"));
            }
        }
        (None, "PKWT") => {
            return Err(AppError::bad("kontrak PKWT wajib memiliki tanggal_selesai"));
        }
        _ => {}
    }
    if let Some(p) = i.masa_percobaan_bulan {
        if i.jenis != "PKWTT" {
            return Err(AppError::bad("masa percobaan hanya berlaku untuk kontrak PKWTT"));
        }
        if !(0..=3).contains(&p) {
            return Err(AppError::bad("masa_percobaan_bulan maksimal 3 bulan menurut UU Ketenagakerjaan"));
        }
    }
    if let Some(c) = &i.catatan { maks(c, "catatan", 1000)?; }
    Ok(())
}

/// Upah minimum (migrasi 014): provinsi wajib; kabupaten/kota
/// opsional (kosong = UMP provinsi); tahun & nilai wajar.
pub fn validasi_upah_minimum(i: &crate::models::UpahMinimumInput) -> AppResult<()> {
    wajib_maks(&i.provinsi, "provinsi", 100)?;
    if let Some(k) = &i.kabupaten_kota { maks(k, "kabupaten_kota", 100)?; }
    if !(2000..=2100).contains(&i.tahun) {
        return Err(AppError::bad("tahun upah minimum harus dalam rentang 2000-2100"));
    }
    if i.nilai <= 0 { return Err(AppError::bad("nilai upah minimum harus lebih besar dari 0")); }
    Ok(())
}

/// Riwayat karier (migrasi 015): tanggal sah; jenis enum; snapshot
/// teks dibatasi panjangnya.
pub fn validasi_karier(i: &crate::models::KarierInput) -> AppResult<()> {
    validasi_tanggal(&i.tanggal_efektif, "tanggal_efektif")?;
    validasi_enum(&i.jenis, "jenis", &JENIS_KARIER)?;
    if let Some(d) = &i.dari { maks(d, "dari", 255)?; }
    if let Some(k) = &i.ke { maks(k, "ke", 255)?; }
    if let Some(k) = &i.keterangan { maks(k, "keterangan", 1000)?; }
    Ok(())
}

/// Surat peringatan (migrasi 015): tingkat enum; alasan wajib;
/// berlaku_sampai tidak boleh sebelum tanggal terbit.
pub fn validasi_sp(i: &crate::models::SpInput) -> AppResult<()> {
    validasi_enum(&i.tingkat, "tingkat", &TINGKAT_SP)?;
    wajib_maks(&i.alasan, "alasan", 1000)?;
    let t = validasi_tanggal(&i.tanggal, "tanggal")?;
    let s = validasi_tanggal(&i.berlaku_sampai, "berlaku_sampai")?;
    if s < t {
        return Err(AppError::bad("berlaku_sampai tidak boleh lebih awal dari tanggal SP"));
    }
    Ok(())
}

pub fn validasi_status_sp(s: &str) -> AppResult<()> { validasi_enum(s, "status", &STATUS_SP) }
pub fn validasi_status_klaim(s: &str) -> AppResult<()> { validasi_enum(s, "status", &STATUS_KLAIM) }
pub fn validasi_status_kasbon(s: &str) -> AppResult<()> { validasi_enum(s, "status", &STATUS_KASBON) }

/// Kategori klaim (migrasi 016): nama wajib.
pub fn validasi_kategori_klaim(nama: &str) -> AppResult<()> { wajib_maks(nama, "nama", 100) }

/// Klaim (migrasi 016): karyawan & kategori sah (dicek pemanggil),
/// tanggal sah, nominal > 0.
pub fn validasi_klaim(i: &crate::models::KlaimInput) -> AppResult<()> {
    validasi_id(i.karyawan_id, "karyawan_id")?;
    validasi_id(i.kategori_id, "kategori_id")?;
    validasi_tanggal(&i.tanggal, "tanggal")?;
    if i.nominal <= 0 { return Err(AppError::bad("nominal klaim harus lebih besar dari 0")); }
    if let Some(k) = &i.keterangan { maks(k, "keterangan", 1000)?; }
    Ok(())
}

/// Kasbon (migrasi 016): nominal & cicilan > 0; cicilan tidak
/// boleh melebihi nominal.
pub fn validasi_kasbon(i: &crate::models::KasbonInput) -> AppResult<()> {
    validasi_id(i.karyawan_id, "karyawan_id")?;
    validasi_tanggal(&i.tanggal, "tanggal")?;
    if i.nominal <= 0 { return Err(AppError::bad("nominal kasbon harus lebih besar dari 0")); }
    if i.cicilan_per_bulan <= 0 { return Err(AppError::bad("cicilan_per_bulan harus lebih besar dari 0")); }
    if i.cicilan_per_bulan > i.nominal {
        return Err(AppError::bad("cicilan_per_bulan tidak boleh melebihi nominal kasbon"));
    }
    if let Some(k) = &i.keterangan { maks(k, "keterangan", 1000)?; }
    Ok(())
}

/// Ubah kasbon: cicilan > 0 (perbandingan terhadap sisa kasbon
/// diperiksa pemanggil yang tahu pembayaran tercatat).
pub fn validasi_kasbon_update(i: &crate::models::KasbonUpdateInput) -> AppResult<()> {
    if i.cicilan_per_bulan <= 0 { return Err(AppError::bad("cicilan_per_bulan harus lebih besar dari 0")); }
    if let Some(k) = &i.keterangan { maks(k, "keterangan", 1000)?; }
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

// ---------- Cabang, THR, pesangon, pelatihan, PDP (migrasi 018-022) ----------

pub fn validasi_cabang(i: &crate::models::CabangInput) -> AppResult<()> {
    wajib_maks(&i.nama, "nama cabang", 100)?;
    wajib_maks(&i.kota, "kota", 100)?;
    if let Some(a) = &i.alamat { maks(a, "alamat", 255)?; }
    Ok(())
}

pub fn validasi_jadwal_thr(i: &crate::models::JadwalThrInput) -> AppResult<()> {
    use chrono::Datelike;
    if i.tahun < 2000 || i.tahun > 2100 {
        return Err(AppError::bad("tahun jadwal THR harus antara 2000 dan 2100"));
    }
    let tgl = validasi_tanggal(&i.tanggal_bayar, "tanggal_bayar")?;
    if tgl.year() != i.tahun {
        return Err(AppError::bad("tanggal_bayar harus berada pada tahun jadwal"));
    }
    if let Some(k) = &i.keterangan { maks(k, "keterangan", 255)?; }
    Ok(())
}

pub fn validasi_status_terbayar(status: &str, label: &str) -> AppResult<()> {
    validasi_enum(status, label, &STATUS_TERBAYAR)
}

pub fn validasi_pesangon_hitung(i: &crate::models::PesangonHitungInput) -> AppResult<()> {
    validasi_id(i.karyawan_id, "karyawan_id")?;
    validasi_tanggal(&i.tanggal_phk, "tanggal_phk")?;
    wajib_maks(&i.alasan_kode, "alasan_kode", 40)?;
    if let Some(g) = i.penggantian_hak {
        if g < 0 { return Err(AppError::bad("penggantian_hak tidak boleh negatif")); }
    }
    if let Some(k) = &i.keterangan { maks(k, "keterangan", 255)?; }
    Ok(())
}

pub fn validasi_pelatihan(i: &crate::models::PelatihanInput) -> AppResult<()> {
    validasi_id(i.karyawan_id, "karyawan_id")?;
    wajib_maks(&i.nama_pelatihan, "nama_pelatihan", 200)?;
    wajib_maks(&i.penyelenggara, "penyelenggara", 150)?;
    let mulai = validasi_tanggal(&i.tanggal_mulai, "tanggal_mulai")?;
    let selesai = validasi_tanggal(&i.tanggal_selesai, "tanggal_selesai")?;
    if selesai < mulai {
        return Err(AppError::bad("tanggal_selesai tidak boleh sebelum tanggal_mulai"));
    }
    if let Some(n) = &i.nomor_sertifikat { maks(n, "nomor_sertifikat", 100)?; }
    if let Some(b) = &i.berlaku_sampai {
        if !b.is_empty() { validasi_tanggal(b, "berlaku_sampai")?; }
    }
    if let Some(k) = &i.keterangan { maks(k, "keterangan", 255)?; }
    Ok(())
}

pub fn validasi_pdp(i: &crate::models::PdpInput) -> AppResult<()> {
    wajib_maks(&i.subjek_nama, "subjek_nama", 150)?;
    validasi_enum(&i.jenis, "jenis", &JENIS_PDP)?;
    validasi_tanggal(&i.tanggal, "tanggal")?;
    if let Some(k) = &i.keterangan { maks(k, "keterangan", 500)?; }
    Ok(())
}

pub fn validasi_status_pdp(status: &str) -> AppResult<()> {
    validasi_enum(status, "status", &STATUS_PDP)
}
