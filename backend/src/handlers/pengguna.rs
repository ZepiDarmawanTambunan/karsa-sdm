//! Manajemen AKUN PENGGUNA — khusus Admin HR.
//!
//! Keputusan user: TIDAK ada register publik ("Biar admin yang buat
//! akun nya"). Akun login hanya lahir dari halaman ini (POST
//! /api/pengguna). Akun TIDAK PERNAH dihapus — dinonaktifkan (prinsip
//! yang sama seperti karyawan yang berelasi): riwayat & tautan
//! karyawannya tetap ada, token yang beredar langsung mati, dan akun
//! bisa diaktifkan kembali kapan saja.
//!
//! password_hash TIDAK PERNAH keluar dalam respons mana pun: semua
//! respons dibangun dari PenggunaResponse yang memang tak memuatnya.
use crate::auth::{hash_password, AuthUser};
use crate::error::{AppError, AppResult, ValidJson};
use crate::models::{PenggunaCreateInput, PenggunaResponse, PenggunaUpdateInput, SandiBaruInput, StatusAkunInput};
use crate::repositories::{KaryawanRepository, UserRepository};
use crate::services::validasi;
use crate::AppState;
use axum::{extract::{Path, State}, Json};
use serde_json::{json, Value};

fn wajib_admin(user: &AuthUser) -> AppResult<()> {
    if user.peran != "Admin HR" {
        return Err(AppError::Forbidden("hanya Admin HR yang boleh mengelola akun pengguna".into()));
    }
    Ok(())
}

async fn resp(st: &AppState, u: crate::entities::user::Model) -> PenggunaResponse {
    let karyawan_nama = match u.karyawan_id {
        Some(kid) => KaryawanRepository::new(st.db.clone()).find_by_id(kid).await.ok().flatten().map(|k| k.nama),
        None => None,
    };
    PenggunaResponse {
        id: u.id, nama: u.nama, email: u.email, peran: u.peran,
        karyawan_id: u.karyawan_id, karyawan_nama, aktif: u.aktif,
    }
}

/// Cek tautan karyawan untuk buat/ubah akun: karyawan harus ADA
/// (→ 404) dan belum tertaut ke akun LAIN (→ 409).
async fn cek_tautan(st: &AppState, karyawan_id: Option<i32>, akun_id_sendiri: Option<i32>) -> AppResult<()> {
    let Some(kid) = karyawan_id else { return Ok(()) };
    let kary = KaryawanRepository::new(st.db.clone());
    kary.find_by_id(kid).await?.ok_or_else(|| AppError::not_found("karyawan untuk tautan tidak ditemukan"))?;
    let users = UserRepository::new(st.db.clone());
    if let Some(lain) = users.find_by_karyawan_id(kid).await? {
        if Some(lain.id) != akun_id_sendiri {
            return Err(validasi::error_tautan_karyawan_duplikat());
        }
    }
    Ok(())
}

pub async fn list(State(st): State<AppState>, user: AuthUser) -> AppResult<Json<Vec<PenggunaResponse>>> {
    wajib_admin(&user)?;
    let repo = UserRepository::new(st.db.clone());
    let rows = repo.list_all().await?;
    let mut out = Vec::new();
    for r in rows { out.push(resp(&st, r).await); }
    Ok(Json(out))
}

pub async fn create(State(st): State<AppState>, user: AuthUser, ValidJson(body): ValidJson<PenggunaCreateInput>) -> AppResult<Json<PenggunaResponse>> {
    wajib_admin(&user)?;
    validasi::validasi_akun(&body.nama, &body.email, &body.peran)?;
    if let Some(kid) = body.karyawan_id { validasi::validasi_id(kid, "karyawan_id")?; }
    validasi::validasi_sandi(&body.password, "password")?;
    let repo = UserRepository::new(st.db.clone());
    if repo.find_by_email(&body.email).await?.is_some() {
        return Err(validasi::error_email_akun_duplikat());
    }
    cek_tautan(&st, body.karyawan_id, None).await?;
    let dibuat = repo.create(&body.nama, &body.email, &hash_password(&body.password), &body.peran, body.karyawan_id).await?;
    crate::services::audit::catat(&crate::repositories::AuditRepository::new(st.db.clone()), Some(&user),
        "BUAT", "pengguna", Some(dibuat.id),
        format!("Membuat akun {} ({})", dibuat.nama, dibuat.peran)).await;
    Ok(Json(resp(&st, dibuat).await))
}

pub async fn update(State(st): State<AppState>, user: AuthUser, Path(raw): Path<String>, ValidJson(body): ValidJson<PenggunaUpdateInput>) -> AppResult<Json<PenggunaResponse>> {
    let id = validasi::parse_id(&raw, "id pengguna")?;
    wajib_admin(&user)?;
    validasi::validasi_akun(&body.nama, &body.email, &body.peran)?;
    if let Some(kid) = body.karyawan_id { validasi::validasi_id(kid, "karyawan_id")?; }
    let repo = UserRepository::new(st.db.clone());
    let target = repo.find_by_id(id).await?
        .ok_or_else(|| AppError::not_found("akun pengguna tidak ditemukan"))?;
    if let Some(lain) = repo.find_by_email(&body.email).await? {
        if lain.id != id { return Err(validasi::error_email_akun_duplikat()); }
    }
    cek_tautan(&st, body.karyawan_id, Some(id)).await?;
    // Pengaman anti-lockout: Admin HR aktif terakhir tidak boleh
    // diturunkan perannya (itu sama saja menonaktifkan akses admin).
    if target.aktif && target.peran == "Admin HR" && body.peran != "Admin HR"
        && repo.count_admin_aktif().await? <= 1 {
        return Err(AppError::bad("tidak dapat mengubah peran Admin HR aktif terakhir; buat Admin HR lain terlebih dahulu"));
    }
    let diubah = repo.update_profil(id, &body.nama, &body.email, &body.peran, body.karyawan_id).await?
        .ok_or_else(|| AppError::not_found("akun pengguna tidak ditemukan"))?;
    crate::services::audit::catat(&crate::repositories::AuditRepository::new(st.db.clone()), Some(&user),
        "UBAH", "pengguna", Some(diubah.id),
        format!("Mengubah akun {} ({})", diubah.nama, diubah.peran)).await;
    Ok(Json(resp(&st, diubah).await))
}

/// Reset kata sandi oleh Admin HR (PUT /api/pengguna/:id/sandi).
/// Ini jalur PEMULIHAN resmi karena email pemulihan belum tersambung:
/// karyawan yang lupa sandi meminta Admin menetapkannya ulang.
pub async fn reset_sandi(State(st): State<AppState>, user: AuthUser, Path(raw): Path<String>, ValidJson(body): ValidJson<SandiBaruInput>) -> AppResult<Json<Value>> {
    let id = validasi::parse_id(&raw, "id pengguna")?;
    wajib_admin(&user)?;
    validasi::validasi_sandi(&body.sandi_baru, "sandi_baru")?;
    let repo = UserRepository::new(st.db.clone());
    let target = repo.update_password(id, &hash_password(&body.sandi_baru)).await?
        .ok_or_else(|| AppError::not_found("akun pengguna tidak ditemukan"))?;
    crate::services::audit::catat(&crate::repositories::AuditRepository::new(st.db.clone()), Some(&user),
        "RESET_SANDI", "pengguna", Some(target.id),
        format!("Mereset kata sandi akun {}", target.nama)).await;
    Ok(Json(json!({ "ok": true, "pesan": "kata sandi akun berhasil direset" })))
}

/// Nonaktifkan/aktifkan akun (PUT /api/pengguna/:id/status).
/// Pengaman anti-lockout total:
/// - Admin tidak dapat menonaktifkan akunnya SENDIRI (400).
/// - Admin HR aktif TERAKHIR tidak dapat dinonaktifkan (400).
/// Akun nonaktif: login ditolak 401 dan token lamanya langsung mati
/// (ekstraktor AuthUser mengecek status ini di setiap request).
pub async fn update_status(State(st): State<AppState>, user: AuthUser, Path(raw): Path<String>, ValidJson(body): ValidJson<StatusAkunInput>) -> AppResult<Json<PenggunaResponse>> {
    let id = validasi::parse_id(&raw, "id pengguna")?;
    wajib_admin(&user)?;
    let repo = UserRepository::new(st.db.clone());
    let target = repo.find_by_id(id).await?
        .ok_or_else(|| AppError::not_found("akun pengguna tidak ditemukan"))?;
    if !body.aktif {
        if id == user.id {
            return Err(AppError::bad("Anda tidak dapat menonaktifkan akun Anda sendiri; minta Admin HR lain untuk melakukannya"));
        }
        if target.aktif && target.peran == "Admin HR" && repo.count_admin_aktif().await? <= 1 {
            return Err(AppError::bad("tidak dapat menonaktifkan Admin HR aktif terakhir; buat Admin HR lain terlebih dahulu"));
        }
    }
    let diubah = repo.update_aktif(id, body.aktif).await?
        .ok_or_else(|| AppError::not_found("akun pengguna tidak ditemukan"))?;
    crate::services::audit::catat(&crate::repositories::AuditRepository::new(st.db.clone()), Some(&user),
        "STATUS", "pengguna", Some(diubah.id),
        format!("Mengubah status akun {} menjadi {}", diubah.nama, if body.aktif { "aktif" } else { "nonaktif" })).await;
    Ok(Json(resp(&st, diubah).await))
}
