//! CABANG (migrasi 018) — master data lokasi kerja. Ringan dan
//! BUKAN multi-tenant: tidak ada isolasi data; semua peran melihat
//! semua cabang. CRUD khusus Admin HR; cabang tidak dihapus —
//! dinonaktifkan (DELETE -> 405).
use crate::auth::AuthUser;
use crate::error::{AppError, AppResult, ValidJson};
use crate::models::{AktifInput, CabangInput, CabangResponse};
use crate::repositories::{AuditRepository, CabangRepository};
use crate::services::{audit, validasi};
use crate::AppState;
use axum::{extract::{Path, State}, Json};
use chrono::Local;

fn sekarang() -> String { Local::now().format("%Y-%m-%dT%H:%M:%S").to_string() }

fn wajib_admin(user: &AuthUser) -> AppResult<()> {
    if user.peran != "Admin HR" {
        return Err(AppError::Forbidden("hanya Admin HR yang boleh mengelola cabang".into()));
    }
    Ok(())
}

pub async fn list(State(st): State<AppState>, _u: AuthUser) -> AppResult<Json<Vec<CabangResponse>>> {
    Ok(Json(CabangRepository::new(st.db.clone()).list().await?))
}

pub async fn create(State(st): State<AppState>, user: AuthUser, ValidJson(body): ValidJson<CabangInput>) -> AppResult<Json<CabangResponse>> {
    wajib_admin(&user)?;
    validasi::validasi_cabang(&body)?;
    let dibuat = CabangRepository::new(st.db.clone())
        .create(body.nama.trim(), body.kota.trim(), body.alamat.as_deref(), &sekarang()).await?;
    audit::catat(&AuditRepository::new(st.db.clone()), Some(&user), "BUAT", "cabang", Some(dibuat.id),
        format!("Membuat cabang {} ({})", dibuat.nama, dibuat.kota)).await;
    Ok(Json(dibuat))
}

pub async fn update(State(st): State<AppState>, user: AuthUser, Path(raw): Path<String>, ValidJson(body): ValidJson<CabangInput>) -> AppResult<Json<CabangResponse>> {
    wajib_admin(&user)?;
    let id = validasi::parse_id(&raw, "id cabang")?;
    validasi::validasi_cabang(&body)?;
    let diubah = CabangRepository::new(st.db.clone())
        .update(id, body.nama.trim(), body.kota.trim(), body.alamat.as_deref(), &sekarang()).await?
        .ok_or_else(|| AppError::not_found("cabang tidak ditemukan"))?;
    audit::catat(&AuditRepository::new(st.db.clone()), Some(&user), "UBAH", "cabang", Some(diubah.id),
        format!("Mengubah cabang {}", diubah.nama)).await;
    Ok(Json(diubah))
}

pub async fn set_aktif(State(st): State<AppState>, user: AuthUser, Path(raw): Path<String>, ValidJson(body): ValidJson<AktifInput>) -> AppResult<Json<CabangResponse>> {
    wajib_admin(&user)?;
    let id = validasi::parse_id(&raw, "id cabang")?;
    let diubah = CabangRepository::new(st.db.clone())
        .set_aktif(id, body.aktif, &sekarang()).await?
        .ok_or_else(|| AppError::not_found("cabang tidak ditemukan"))?;
    audit::catat(&AuditRepository::new(st.db.clone()), Some(&user), "STATUS", "cabang", Some(diubah.id),
        format!("Cabang {} -> {}", diubah.nama, if body.aktif { "Aktif" } else { "Nonaktif" })).await;
    Ok(Json(diubah))
}

pub async fn hapus_tidak_didukung() -> axum::response::Response {
    use axum::response::IntoResponse;
    AppError::bad("cabang tidak dihapus; gunakan nonaktifkan").into_response()
}
