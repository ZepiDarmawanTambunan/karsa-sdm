//! PERMINTAAN HAK SUBJEK DATA — UU PDP (migrasi 022).
//! Khusus Admin HR. Mencatat PROSES: status SELESAI pada
//! PENGHAPUSAN tidak menghapus data inti — tindak lanjutnya
//! penonaktifan/anonimisasi manual oleh Admin HR di luar sistem.
use crate::auth::AuthUser;
use crate::error::{AppError, AppResult, ValidJson, ValidQuery};
use crate::models::{PdpInput, PdpResponse, PdpStatusInput};
use crate::repositories::{AuditRepository, PdpRepository};
use crate::services::{audit, validasi};
use crate::AppState;
use axum::{extract::{Path, State}, Json};
use chrono::Local;
use serde::Deserialize;

fn sekarang() -> String { Local::now().format("%Y-%m-%dT%H:%M:%S").to_string() }

fn wajib_admin(user: &AuthUser) -> AppResult<()> {
    if user.peran != "Admin HR" {
        return Err(AppError::Forbidden("hanya Admin HR yang boleh mengelola permintaan PDP".into()));
    }
    Ok(())
}

#[derive(Deserialize)]
pub struct ListQuery { pub status: Option<String> }

pub async fn list(State(st): State<AppState>, user: AuthUser, ValidQuery(q): ValidQuery<ListQuery>) -> AppResult<Json<Vec<PdpResponse>>> {
    wajib_admin(&user)?;
    Ok(Json(PdpRepository::new(st.db.clone()).list(q.status.as_deref()).await?))
}

pub async fn create(State(st): State<AppState>, user: AuthUser, ValidJson(body): ValidJson<PdpInput>) -> AppResult<Json<PdpResponse>> {
    wajib_admin(&user)?;
    validasi::validasi_pdp(&body)?;
    let dibuat = PdpRepository::new(st.db.clone()).create(
        body.karyawan_id, body.subjek_nama.trim(), &body.jenis, &body.tanggal,
        body.keterangan.as_deref(), &sekarang(),
    ).await?;
    audit::catat(&AuditRepository::new(st.db.clone()), Some(&user), "BUAT", "pdp", Some(dibuat.id),
        format!("Permintaan PDP {} dari {}", dibuat.jenis, dibuat.subjek_nama)).await;
    Ok(Json(dibuat))
}

pub async fn update_status(State(st): State<AppState>, user: AuthUser, Path(raw): Path<String>, ValidJson(body): ValidJson<PdpStatusInput>) -> AppResult<Json<PdpResponse>> {
    wajib_admin(&user)?;
    let id = validasi::parse_id(&raw, "id permintaan PDP")?;
    validasi::validasi_status_pdp(&body.status)?;
    let repo = PdpRepository::new(st.db.clone());
    let existing = repo.find(id).await?.ok_or_else(|| AppError::not_found("permintaan PDP tidak ditemukan"))?;
    // Penangan dibekukan sebagai snapshot nama pengguna yang
    // memproses; tanggal_selesai terisi saat status akhir SELESAI.
    let penangan = if body.status == "MENUNGGU" { None } else { Some(user.nama.as_str()) };
    let selesai = if body.status == "SELESAI" {
        Some(Local::now().format("%Y-%m-%d").to_string())
    } else if body.status == "MENUNGGU" || body.status == "DIPROSES" {
        None
    } else {
        existing.tanggal_selesai.clone()
    };
    let diubah = repo.update_status(id, &body.status, penangan, selesai.as_deref(), &sekarang()).await?
        .ok_or_else(|| AppError::not_found("permintaan PDP tidak ditemukan"))?;
    audit::catat(&AuditRepository::new(st.db.clone()), Some(&user), "STATUS", "pdp", Some(id),
        format!("Permintaan PDP #{} ({}) {} -> {}", id, diubah.jenis, existing.status, body.status)).await;
    Ok(Json(diubah))
}

pub async fn hapus_tidak_didukung() -> axum::response::Response {
    use axum::response::IntoResponse;
    AppError::bad("catatan permintaan PDP tidak dihapus; ubah statusnya").into_response()
}
