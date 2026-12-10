//! DOKUMEN & UPLOAD (migrasi 005).
//!
//! Berkas diunggah lewat multipart ke karyawan / kandidat / cuti /
//! perjalanan dinas (pemilik DINAS, migrasi 006),
//! disimpan di folder `upload_dir` (state) dengan nama acak UUID +
//! ekstensi dari MAGIC BYTES (tidak pernah dari nama asli), dan
//! metadata-nya dicatat lewat DokumenRepository (SeaORM hanya di
//! Repository). Unduh selalu lewat otorisasi di handler ini —
//! nama_simpan/path fisik TIDAK PERNAH keluar dalam respons.
//!
//! Aturan akses yang diterapkan:
//! - Unggah dokumen karyawan & kandidat: hanya Admin HR / Manajer.
//!   Unggah lampiran cuti & perjalanan dinas: peran login mana pun.
//! - Daftar dokumen karyawan/kandidat: semua peran login. Daftar
//!   dokumen cuti & perjalanan dinas: Admin HR / Manajer, atau user
//!   yang akunnya tertaut ke karyawan pemilik pengajuan
//!   (AuthUser.karyawan_id — ekstraktor kini membawa tautan ini dari
//!   baris user di DB).
//! - Unduh per dokumen: Admin HR & Manajer selalu boleh; peran lain
//!   bila ia pengunggahnya (diupload_oleh_id), atau dokumen milik
//!   karyawan yang tertaut akunnya, atau dokumen milik cuti dari
//!   karyawan tertautnya. Dokumen ARSIP (aktif=false) hanya terlihat
//!   Admin HR: peran lain mendapat 404 agar keberadaannya tak bocor.
//! - Arsip & pulihkan: hanya Admin HR. Mengarsipkan yang sudah arsip
//!   / memulihkan yang masih aktif → 409 CONFLICT.
//! - Daftar `?termasuk_arsip=true`: mengembalikan juga dokumen
//!   arsip, khusus Admin HR (permintaan peran lain diabaikan) —
//!   dasar seksi "Dokumen Terarsip" & tombol Pulihkan di UI.
use crate::auth::AuthUser;
use crate::error::{AppError, AppResult, ValidQuery};
use crate::models::DokumenResponse;
use crate::repositories::{CutiRepository, DokumenRepository, KandidatRepository, KaryawanRepository, PerjalananRepository};
use crate::services::validasi;
use crate::AppState;
use axum::{
    body::Body,
    extract::{Multipart, Path, State},
    http::{header, StatusCode},
    response::Response,
    Json,
};
use serde::Deserialize;

/// `?termasuk_arsip=true` — hanya berpengaruh untuk Admin HR;
/// peran lain tetap hanya menerima dokumen aktif.
#[derive(Deserialize)]
pub struct DokumenListQuery { pub termasuk_arsip: Option<bool> }

pub fn dok_resp(m: crate::entities::dokumen::Model) -> DokumenResponse {
    DokumenResponse {
        id: m.id, pemilik_tipe: m.pemilik_tipe, pemilik_id: m.pemilik_id,
        kategori: m.kategori, nama_asli: m.nama_asli, mime: m.mime, ukuran: m.ukuran,
        diupload_oleh: m.pengunggah_snapshot, aktif: m.aktif, dibuat_pada: m.dibuat_pada,
    }
}

fn wajib_pengelola(user: &AuthUser) -> AppResult<()> {
    if user.peran != "Admin HR" && user.peran != "Manajer" {
        return Err(AppError::Forbidden("hanya Admin HR atau Manajer yang boleh mengunggah dokumen ini".into()));
    }
    Ok(())
}

/// Batas total body multipart yang masih dibaca handler. Route
/// upload menonaktifkan DefaultBodyLimit framework (lihat lib.rs),
/// jadi batas ditegakkan di sini saat membaca streaming: body yang
/// melewati angka ini berhenti dibaca dan ditolak 413 — memori tidak
/// pernah menampung body absurd tanpa batas.
const MAKS_TOTAL_BODY: usize = 25 * 1024 * 1024;

/// Petakan galat multipart ke format error tunggal: 413 bawaan
/// (body/field terlalu besar) → PayloadTooLarge; sisanya 400.
fn petakan_multipart(e: axum::extract::multipart::MultipartError) -> AppError {
    eprintln!("[karsa-api] multipart ditolak: {e}");
    if e.status() == StatusCode::PAYLOAD_TOO_LARGE {
        AppError::PayloadTooLarge("ukuran berkas melebihi batas maksimal 5 MB".into())
    } else {
        AppError::bad("isi multipart tidak valid: kirim field teks 'kategori' dan field berkas 'file'")
    }
}

/// Pastikan pemilik dokumen ada → 404 bila tidak.
async fn pastikan_pemilik(st: &AppState, pemilik_tipe: &str, pemilik_id: i32) -> AppResult<()> {
    let ada = match pemilik_tipe {
        validasi::PEMILIK_KARYAWAN => KaryawanRepository::new(st.db.clone()).find_by_id(pemilik_id).await?.is_some(),
        validasi::PEMILIK_KANDIDAT => KandidatRepository::new(st.db.clone()).find_by_id(pemilik_id).await?.is_some(),
        validasi::PEMILIK_DINAS => PerjalananRepository::new(st.db.clone()).find_by_id(pemilik_id).await?.is_some(),
        validasi::PEMILIK_KLAIM => crate::repositories::KlaimRepository::new(st.db.clone()).find_klaim(pemilik_id).await?.is_some(),
        validasi::PEMILIK_PELATIHAN => crate::repositories::PelatihanRepository::new(st.db.clone()).find(pemilik_id).await?.is_some(),
        _ => CutiRepository::new(st.db.clone()).find_by_id(pemilik_id).await?.is_some(),
    };
    if ada { Ok(()) } else { Err(AppError::not_found("pemilik dokumen tidak ditemukan")) }
}

async fn unggah(st: &AppState, user: &AuthUser, pemilik_tipe: &str, raw_id: &str, mut multipart: Multipart) -> AppResult<Json<DokumenResponse>> {
    // Urutan: peran dulu (401 dari ekstraktor sudah terjadi sebelum
    // handler; di sini 403), lalu id path (400), lalu pemilik (404).
    // Lampiran pengajuan (CUTI & DINAS) boleh diunggah peran login
    // mana pun; dokumen karyawan/kandidat hanya pengelola.
    if pemilik_tipe != validasi::PEMILIK_CUTI && pemilik_tipe != validasi::PEMILIK_DINAS && pemilik_tipe != validasi::PEMILIK_KLAIM {
        wajib_pengelola(user)?;
    }
    let pemilik_id = validasi::parse_id(raw_id, "id pemilik dokumen")?;
    pastikan_pemilik(st, pemilik_tipe, pemilik_id).await?;

    // Baca field multipart SATU kali secara STREAMING per chunk:
    // "kategori" (teks) & "file". DefaultBodyLimit route ini
    // dinonaktifkan, jadi batas ditegakkan di sini dengan akumulasi
    // terbatas — berkas berhenti dibaca begitu melewati 5 MB dan
    // seluruh body berhenti begitu total melewati MAKS_TOTAL_BODY;
    // keduanya → 413 PAYLOAD_TOO_LARGE format tunggal.
    let mut kategori: Option<String> = None;
    let mut berkas: Option<(String, Vec<u8>)> = None;
    let mut total: usize = 0;
    while let Some(mut field) = multipart.next_field().await.map_err(petakan_multipart)? {
        let nama = field.name().unwrap_or("").to_string();
        let nama_asli = if nama == "file" {
            Some(field.file_name().map(|s| s.to_string()).unwrap_or_else(|| "berkas".to_string()))
        } else { None };
        let mut isi: Vec<u8> = Vec::new();
        while let Some(chunk) = field.chunk().await.map_err(petakan_multipart)? {
            total += chunk.len();
            if total > MAKS_TOTAL_BODY {
                return Err(AppError::PayloadTooLarge("ukuran total unggahan melebihi batas maksimal 25 MB".into()));
            }
            if nama == "file" {
                if isi.len() + chunk.len() > validasi::MAKS_UKURAN_DOKUMEN {
                    return Err(AppError::PayloadTooLarge("ukuran berkas melebihi batas maksimal 5 MB".into()));
                }
                isi.extend_from_slice(&chunk);
            } else if nama == "kategori" {
                isi.extend_from_slice(&chunk);
            }
            // Field lain: dihitung ke total, isinya dibuang.
        }
        if nama == "kategori" {
            kategori = Some(String::from_utf8(isi)
                .map_err(|_| AppError::bad("field 'kategori' harus berupa teks"))?);
        } else if nama == "file" {
            berkas = Some((nama_asli.unwrap_or_else(|| "berkas".to_string()), isi));
        }
    }

    let kategori = kategori.ok_or_else(|| AppError::bad("kategori wajib diisi"))?;
    validasi::validasi_kategori_dokumen(pemilik_tipe, &kategori)?;
    let (nama_asli, bytes) = berkas.ok_or_else(|| AppError::bad("berkas wajib dilampirkan pada field 'file'"))?;
    if bytes.is_empty() {
        return Err(AppError::bad("berkas tidak boleh kosong"));
    }
    if bytes.len() > validasi::MAKS_UKURAN_DOKUMEN {
        return Err(AppError::PayloadTooLarge("ukuran berkas melebihi batas maksimal 5 MB".into()));
    }
    // Tipe dari MAGIC BYTES: tak dikenal / tak diizinkan untuk
    // pemilik ini → 415 (mis. .pdf berisi teks, .docx untuk karyawan).
    let (mime, ekstensi) = validasi::deteksi_tipe(&bytes)
        .ok_or_else(|| AppError::UnsupportedMediaType("tipe berkas tidak dikenal; unggah berkas PDF, JPEG, atau PNG yang asli".into()))?;
    if !validasi::tipe_dokumen_diizinkan(pemilik_tipe, mime) {
        return Err(AppError::UnsupportedMediaType("tipe berkas ini tidak diizinkan untuk dokumen tersebut".into()));
    }

    // Nama simpan acak: UUID + ekstensi kanonik dari deteksi magic.
    let nama_simpan = format!("{}.{}", uuid::Uuid::new_v4(), ekstensi);
    tokio::fs::create_dir_all(&st.upload_dir).await
        .map_err(|e| AppError::Internal(format!("folder unggahan tidak dapat dibuat: {e}")))?;
    let tujuan = std::path::Path::new(&st.upload_dir).join(&nama_simpan);
    tokio::fs::write(&tujuan, &bytes).await
        .map_err(|e| AppError::Internal(format!("berkas gagal disimpan: {e}")))?;

    let dibuat_pada = chrono::Local::now().format("%Y-%m-%dT%H:%M:%S").to_string();
    let repo = DokumenRepository::new(st.db.clone());
    let m = repo.create(pemilik_tipe, pemilik_id, &kategori, &nama_asli, &nama_simpan, mime, bytes.len() as i64, user.id, &user.nama, &dibuat_pada).await?;
    Ok(Json(dok_resp(m)))
}

pub async fn upload_karyawan(State(st): State<AppState>, user: AuthUser, Path(id): Path<String>, multipart: Multipart) -> AppResult<Json<DokumenResponse>> {
    unggah(&st, &user, validasi::PEMILIK_KARYAWAN, &id, multipart).await
}
pub async fn upload_kandidat(State(st): State<AppState>, user: AuthUser, Path(id): Path<String>, multipart: Multipart) -> AppResult<Json<DokumenResponse>> {
    unggah(&st, &user, validasi::PEMILIK_KANDIDAT, &id, multipart).await
}
pub async fn upload_cuti(State(st): State<AppState>, user: AuthUser, Path(id): Path<String>, multipart: Multipart) -> AppResult<Json<DokumenResponse>> {
    unggah(&st, &user, validasi::PEMILIK_CUTI, &id, multipart).await
}
pub async fn upload_perjalanan(State(st): State<AppState>, user: AuthUser, Path(id): Path<String>, multipart: Multipart) -> AppResult<Json<DokumenResponse>> {
    unggah(&st, &user, validasi::PEMILIK_DINAS, &id, multipart).await
}
pub async fn upload_klaim(State(st): State<AppState>, user: AuthUser, Path(id): Path<String>, multipart: Multipart) -> AppResult<Json<DokumenResponse>> {
    unggah(&st, &user, validasi::PEMILIK_KLAIM, &id, multipart).await
}
pub async fn upload_pelatihan(State(st): State<AppState>, user: AuthUser, Path(id): Path<String>, multipart: Multipart) -> AppResult<Json<DokumenResponse>> {
    unggah(&st, &user, validasi::PEMILIK_PELATIHAN, &id, multipart).await
}

async fn daftar(st: &AppState, user: &AuthUser, pemilik_tipe: &str, raw_id: &str, termasuk_arsip: bool) -> AppResult<Json<Vec<DokumenResponse>>> {
    let pemilik_id = validasi::parse_id(raw_id, "id pemilik dokumen")?;
    pastikan_pemilik(st, pemilik_tipe, pemilik_id).await?;
    if (pemilik_tipe == validasi::PEMILIK_CUTI || pemilik_tipe == validasi::PEMILIK_DINAS || pemilik_tipe == validasi::PEMILIK_KLAIM)
        && user.peran != "Admin HR" && user.peran != "Manajer" {
        // Daftar lampiran pengajuan (cuti / perjalanan dinas /
        // klaim): hanya pengelola, atau user yang akunnya tertaut
        // ke karyawan pemilik pengajuan ini.
        let pemilik_karyawan_id = if pemilik_tipe == validasi::PEMILIK_CUTI {
            CutiRepository::new(st.db.clone()).find_by_id(pemilik_id).await?
                .ok_or_else(|| AppError::not_found("pemilik dokumen tidak ditemukan"))?.karyawan_id
        } else if pemilik_tipe == validasi::PEMILIK_KLAIM {
            crate::repositories::KlaimRepository::new(st.db.clone()).find_klaim(pemilik_id).await?
                .ok_or_else(|| AppError::not_found("pemilik dokumen tidak ditemukan"))?.karyawan_id
        } else {
            PerjalananRepository::new(st.db.clone()).find_by_id(pemilik_id).await?
                .ok_or_else(|| AppError::not_found("pemilik dokumen tidak ditemukan"))?.karyawan_id
        };
        if user.karyawan_id != Some(pemilik_karyawan_id) {
            return Err(AppError::Forbidden("Anda tidak berhak melihat lampiran pengajuan ini".into()));
        }
    }
    let repo = DokumenRepository::new(st.db.clone());
    // Dokumen arsip hanya terlihat Admin HR — permintaan
    // termasuk_arsip dari peran lain diabaikan (tetap aktif saja).
    let rows = if termasuk_arsip && user.peran == "Admin HR" {
        repo.list_semua_by_pemilik(pemilik_tipe, pemilik_id).await?
    } else {
        repo.list_aktif_by_pemilik(pemilik_tipe, pemilik_id).await?
    };
    Ok(Json(rows.into_iter().map(dok_resp).collect()))
}

pub async fn list_karyawan(State(st): State<AppState>, user: AuthUser, Path(id): Path<String>, ValidQuery(q): ValidQuery<DokumenListQuery>) -> AppResult<Json<Vec<DokumenResponse>>> {
    daftar(&st, &user, validasi::PEMILIK_KARYAWAN, &id, q.termasuk_arsip.unwrap_or(false)).await
}
pub async fn list_kandidat(State(st): State<AppState>, user: AuthUser, Path(id): Path<String>, ValidQuery(q): ValidQuery<DokumenListQuery>) -> AppResult<Json<Vec<DokumenResponse>>> {
    daftar(&st, &user, validasi::PEMILIK_KANDIDAT, &id, q.termasuk_arsip.unwrap_or(false)).await
}
pub async fn list_cuti(State(st): State<AppState>, user: AuthUser, Path(id): Path<String>, ValidQuery(q): ValidQuery<DokumenListQuery>) -> AppResult<Json<Vec<DokumenResponse>>> {
    daftar(&st, &user, validasi::PEMILIK_CUTI, &id, q.termasuk_arsip.unwrap_or(false)).await
}
pub async fn list_perjalanan(State(st): State<AppState>, user: AuthUser, Path(id): Path<String>, ValidQuery(q): ValidQuery<DokumenListQuery>) -> AppResult<Json<Vec<DokumenResponse>>> {
    daftar(&st, &user, validasi::PEMILIK_DINAS, &id, q.termasuk_arsip.unwrap_or(false)).await
}
pub async fn list_klaim(State(st): State<AppState>, user: AuthUser, Path(id): Path<String>, ValidQuery(q): ValidQuery<DokumenListQuery>) -> AppResult<Json<Vec<DokumenResponse>>> {
    daftar(&st, &user, validasi::PEMILIK_KLAIM, &id, q.termasuk_arsip.unwrap_or(false)).await
}
pub async fn list_pelatihan(State(st): State<AppState>, user: AuthUser, Path(id): Path<String>, ValidQuery(q): ValidQuery<DokumenListQuery>) -> AppResult<Json<Vec<DokumenResponse>>> {
    daftar(&st, &user, validasi::PEMILIK_PELATIHAN, &id, q.termasuk_arsip.unwrap_or(false)).await
}

/// Hak unduh peran non-pengelola (lihat aturan di kepala modul).
async fn boleh_unduh(st: &AppState, user: &AuthUser, doc: &crate::entities::dokumen::Model) -> AppResult<bool> {
    if user.peran == "Admin HR" || user.peran == "Manajer" { return Ok(true); }
    if doc.diupload_oleh_id == user.id { return Ok(true); }
    match doc.pemilik_tipe.as_str() {
        validasi::PEMILIK_KARYAWAN => Ok(user.karyawan_id == Some(doc.pemilik_id)),
        validasi::PEMILIK_CUTI => {
            let cuti = CutiRepository::new(st.db.clone()).find_by_id(doc.pemilik_id).await?;
            Ok(match cuti { Some(c) => user.karyawan_id == Some(c.karyawan_id), None => false })
        }
        validasi::PEMILIK_DINAS => {
            let perjalanan = PerjalananRepository::new(st.db.clone()).find_by_id(doc.pemilik_id).await?;
            Ok(match perjalanan { Some(p) => user.karyawan_id == Some(p.karyawan_id), None => false })
        }
        validasi::PEMILIK_KLAIM => {
            let klaim = crate::repositories::KlaimRepository::new(st.db.clone()).find_klaim(doc.pemilik_id).await?;
            Ok(match klaim { Some(k) => user.karyawan_id == Some(k.karyawan_id), None => false })
        }
        validasi::PEMILIK_PELATIHAN => {
            let pelatihan = crate::repositories::PelatihanRepository::new(st.db.clone()).find(doc.pemilik_id).await?;
            Ok(match pelatihan { Some(p) => user.karyawan_id == Some(p.karyawan_id), None => false })
        }
        _ => Ok(false),
    }
}

pub async fn unduh(State(st): State<AppState>, user: AuthUser, Path(raw): Path<String>) -> AppResult<Response> {
    let id = validasi::parse_id(&raw, "id dokumen")?;
    let repo = DokumenRepository::new(st.db.clone());
    let doc = repo.find_by_id(id).await?
        .ok_or_else(|| AppError::not_found("dokumen tidak ditemukan"))?;
    // Dokumen arsip hanya terlihat Admin HR; peran lain 404.
    if !doc.aktif && user.peran != "Admin HR" {
        return Err(AppError::not_found("dokumen tidak ditemukan"));
    }
    if !boleh_unduh(&st, &user, &doc).await? {
        return Err(AppError::Forbidden("Anda tidak berhak mengunduh dokumen ini".into()));
    }
    let path = std::path::Path::new(&st.upload_dir).join(&doc.nama_simpan);
    let bytes = tokio::fs::read(&path).await
        .map_err(|e| AppError::Internal(format!("berkas dokumen hilang di disk: {e}")))?;
    let aman: String = doc.nama_asli.chars()
        .map(|c| if c == '"' || c == '\\' || c == '\n' || c == '\r' { '_' } else { c }).collect();
    let aman = if aman.trim().is_empty() { "berkas".to_string() } else { aman };
    Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, doc.mime.clone())
        .header(header::CONTENT_DISPOSITION, format!("attachment; filename=\"{aman}\""))
        .body(Body::from(bytes))
        .map_err(|e| AppError::Internal(format!("respons unduhan gagal dibangun: {e}")))
}

/// Arsipkan dokumen (DELETE /dokumen/:id) — hanya Admin HR.
/// Berkas fisik & metadata TETAP disimpan; yang berubah hanya aktif.
pub async fn arsip(State(st): State<AppState>, user: AuthUser, Path(raw): Path<String>) -> AppResult<Json<DokumenResponse>> {
    if user.peran != "Admin HR" {
        return Err(AppError::Forbidden("hanya Admin HR yang boleh mengarsipkan dokumen".into()));
    }
    let id = validasi::parse_id(&raw, "id dokumen")?;
    let repo = DokumenRepository::new(st.db.clone());
    let doc = repo.find_by_id(id).await?
        .ok_or_else(|| AppError::not_found("dokumen tidak ditemukan"))?;
    if !doc.aktif {
        return Err(AppError::conflict("dokumen sudah diarsipkan"));
    }
    let m = repo.arsip(id).await?
        .ok_or_else(|| AppError::not_found("dokumen tidak ditemukan"))?;
    Ok(Json(dok_resp(m)))
}

/// Pulihkan dokumen arsip (PUT /dokumen/:id/pulihkan) — hanya Admin HR.
pub async fn pulihkan(State(st): State<AppState>, user: AuthUser, Path(raw): Path<String>) -> AppResult<Json<DokumenResponse>> {
    if user.peran != "Admin HR" {
        return Err(AppError::Forbidden("hanya Admin HR yang boleh memulihkan dokumen".into()));
    }
    let id = validasi::parse_id(&raw, "id dokumen")?;
    let repo = DokumenRepository::new(st.db.clone());
    let doc = repo.find_by_id(id).await?
        .ok_or_else(|| AppError::not_found("dokumen tidak ditemukan"))?;
    if doc.aktif {
        return Err(AppError::conflict("dokumen masih aktif; tidak ada yang perlu dipulihkan"));
    }
    let m = repo.pulihkan(id).await?
        .ok_or_else(|| AppError::not_found("dokumen tidak ditemukan"))?;
    Ok(Json(dok_resp(m)))
}
