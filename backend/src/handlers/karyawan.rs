use crate::auth::AuthUser;
use crate::error::{AppError, AppResult, ValidJson, ValidQuery};
use crate::models::{KaryawanInput, KaryawanResponse, StatusInput};
use crate::repositories::KaryawanRepository;
use crate::services::validasi;
use crate::AppState;
use axum::{extract::{Path, State}, Json};
use serde::Deserialize;

#[derive(Deserialize)]
pub struct ListQuery { pub search: Option<String>, pub divisi: Option<String>, pub status: Option<String> }

pub async fn list(State(st): State<AppState>, _u: AuthUser, ValidQuery(q): ValidQuery<ListQuery>) -> AppResult<Json<Vec<KaryawanResponse>>> {
    // Query tervalidasi: status bila diisi harus anggota enum.
    if let Some(s) = &q.status { if !s.is_empty() { validasi::validasi_status_karyawan(s)?; } }
    let repo = KaryawanRepository::new(st.db.clone());
    Ok(Json(repo.list(q.search.as_deref(), q.divisi.as_deref(), q.status.as_deref()).await?))
}
pub async fn get_one(State(st): State<AppState>, _u: AuthUser, Path(raw): Path<String>) -> AppResult<Json<KaryawanResponse>> {
    let id = validasi::parse_id(&raw, "id karyawan")?;
    let repo = KaryawanRepository::new(st.db.clone());
    repo.find_by_id(id).await?.map(Json).ok_or_else(|| AppError::not_found("karyawan tidak ditemukan"))
}
/// Atasan langsung (migrasi 012): bila diisi harus karyawan yang
/// ada (404) dan bukan diri sendiri (400).
async fn cek_atasan(st: &AppState, atasan_id: Option<i32>, diri_sendiri: Option<i32>) -> AppResult<()> {
    if let Some(a) = atasan_id {
        if diri_sendiri == Some(a) {
            return Err(AppError::bad("karyawan tidak dapat menjadi atasan bagi dirinya sendiri"));
        }
        KaryawanRepository::new(st.db.clone()).find_by_id(a).await?
            .ok_or_else(|| AppError::not_found("karyawan atasan tidak ditemukan"))?;
    }
    Ok(())
}

pub async fn create(State(st): State<AppState>, _u: AuthUser, ValidJson(body): ValidJson<KaryawanInput>) -> AppResult<Json<KaryawanResponse>> {
    // Validator lapisan Service berjalan SEBELUM Repository disentuh.
    validasi::validasi_karyawan(&body)?;
    let repo = KaryawanRepository::new(st.db.clone());
    // Keunikan email karyawan → 409 CONFLICT.
    if repo.find_by_email(&body.email).await?.is_some() {
        return Err(validasi::error_email_duplikat());
    }
    cek_atasan(&st, body.atasan_id, None).await?;
    Ok(Json(repo.create(&body).await?))
}
pub async fn update(State(st): State<AppState>, _u: AuthUser, Path(raw): Path<String>, ValidJson(body): ValidJson<KaryawanInput>) -> AppResult<Json<KaryawanResponse>> {
    let id = validasi::parse_id(&raw, "id karyawan")?;
    validasi::validasi_karyawan(&body)?;
    let repo = KaryawanRepository::new(st.db.clone());
    if let Some(lain) = repo.find_by_email(&body.email).await? {
        if lain.id != id { return Err(validasi::error_email_duplikat()); }
    }
    cek_atasan(&st, body.atasan_id, Some(id)).await?;
    repo.update(id, &body).await?.map(Json).ok_or_else(|| AppError::not_found("karyawan tidak ditemukan"))
}
/// Daftar divisi DINAMIS dari database (distinct kolom divisi karyawan).
/// Dipakai filter & form di frontend agar tidak ada daftar divisi hardcode.
pub async fn divisi_list(State(st): State<AppState>, _u: AuthUser) -> AppResult<Json<Vec<String>>> {
    let repo = KaryawanRepository::new(st.db.clone());
    Ok(Json(repo.list_divisi().await?))
}

/// DELETE /karyawan/:id tidak lagi menghapus apa pun: selalu 405 dengan
/// penjelasan, dalam format error tunggal API.
pub async fn hapus_tidak_didukung() -> axum::response::Response {
    use axum::response::IntoResponse;
    AppError::respons(axum::http::StatusCode::METHOD_NOT_ALLOWED, "METHOD_NOT_ALLOWED",
        "Karyawan tidak dapat dihapus karena memiliki riwayat terkait. Gunakan perubahan status menjadi Nonaktif.")
        .into_response()
}

/// Ubah status karyawan — PENGGANTI fitur hapus. Karyawan yang berelasi
/// (absensi, cuti, payroll, kinerja, onboarding) tidak dihapus, melainkan
/// dinonaktifkan: riwayatnya tetap utuh. Hanya Admin HR yang boleh
/// (peran lain 403 — pola yang sama seperti persetujuan cuti).
pub async fn update_status(State(st): State<AppState>, user: AuthUser, Path(raw): Path<String>, ValidJson(body): ValidJson<StatusInput>) -> AppResult<Json<KaryawanResponse>> {
    let id = validasi::parse_id(&raw, "id karyawan")?;
    if user.peran != "Admin HR" {
        return Err(AppError::Forbidden("hanya Admin HR yang boleh mengaktifkan/menonaktifkan karyawan".into()));
    }
    validasi::validasi_status_karyawan(&body.status)?;
    let repo = KaryawanRepository::new(st.db.clone());
    repo.update_status(id, &body.status).await?.map(Json).ok_or_else(|| AppError::not_found("karyawan tidak ditemukan"))
}
