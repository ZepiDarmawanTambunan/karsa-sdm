//! THR (migrasi 019, Permenaker 6/2016).
//!
//! Jadwal per tahun dibuat Admin HR/Manajer; penerima dihitung
//! (snapshot) saat dibuat & saat "hitung ulang" selama RENCANA.
//! Status TERBAYAR membekukan jadwal; THR terbayar masuk payroll
//! bulan tanggal_bayar sebagai penghasilan KENA PAJAK (perlakuan
//! pajak: digabung ke bruto bulan pembayaran — lihat README,
//! perlu konfirmasi konsultan pajak).
use crate::auth::AuthUser;
use crate::error::{AppError, AppResult, ValidJson};
use crate::models::{JadwalThrInput, JadwalThrResponse, StatusJadwalInput, ThrPenerimaResponse};
use crate::repositories::{AuditRepository, ThrRepository};
use crate::services::{audit, thr as svc, validasi};
use crate::AppState;
use axum::{extract::{Path, State}, Json};
use chrono::Local;

fn sekarang() -> String { Local::now().format("%Y-%m-%dT%H:%M:%S").to_string() }

fn wajib_hr_manajer(user: &AuthUser) -> AppResult<()> {
    if user.peran != "Admin HR" && user.peran != "Manajer" {
        return Err(AppError::Forbidden("hanya Admin HR atau Manajer yang boleh mengelola THR".into()));
    }
    Ok(())
}

async fn respons(st: &AppState, j: &crate::entities::jadwal_thr::Model) -> JadwalThrResponse {
    let penerima = ThrRepository::new(st.db.clone()).list_penerima(j.id).await.unwrap_or_default();
    JadwalThrResponse {
        id: j.id, tahun: j.tahun, tanggal_bayar: j.tanggal_bayar.clone(),
        keterangan: j.keterangan.clone(), status: j.status.clone(),
        jumlah_penerima: penerima.len() as i64,
        total_nominal: penerima.iter().map(|p| p.nominal).sum(),
        dibuat_pada: j.dibuat_pada.clone(), diubah_pada: j.diubah_pada.clone(),
        dibayar_pada: j.dibayar_pada.clone(),
    }
}

pub async fn list(State(st): State<AppState>, _u: AuthUser) -> AppResult<Json<Vec<JadwalThrResponse>>> {
    let repo = ThrRepository::new(st.db.clone());
    let mut out = Vec::new();
    for j in repo.list_jadwal().await? { out.push(respons(&st, &j).await); }
    Ok(Json(out))
}

pub async fn detail(State(st): State<AppState>, _u: AuthUser, Path(raw): Path<String>) -> AppResult<Json<serde_json::Value>> {
    let id = validasi::parse_id(&raw, "id jadwal THR")?;
    let repo = ThrRepository::new(st.db.clone());
    let j = repo.find_jadwal(id).await?.ok_or_else(|| AppError::not_found("jadwal THR tidak ditemukan"))?;
    let penerima = repo.list_penerima(id).await?;
    Ok(Json(serde_json::json!({
        "jadwal": respons(&st, &j).await,
        "penerima": penerima,
    })))
}

pub async fn penerima(State(st): State<AppState>, _u: AuthUser, Path(raw): Path<String>) -> AppResult<Json<Vec<ThrPenerimaResponse>>> {
    let id = validasi::parse_id(&raw, "id jadwal THR")?;
    let repo = ThrRepository::new(st.db.clone());
    if repo.find_jadwal(id).await?.is_none() {
        return Err(AppError::not_found("jadwal THR tidak ditemukan"));
    }
    Ok(Json(repo.list_penerima(id).await?))
}

pub async fn create(State(st): State<AppState>, user: AuthUser, ValidJson(body): ValidJson<JadwalThrInput>) -> AppResult<Json<JadwalThrResponse>> {
    wajib_hr_manajer(&user)?;
    validasi::validasi_jadwal_thr(&body)?;
    let repo = ThrRepository::new(st.db.clone());
    if repo.find_jadwal_tahun(body.tahun).await?.is_some() {
        return Err(AppError::conflict(format!("jadwal THR tahun {} sudah ada; ubah jadwal yang ada", body.tahun)));
    }
    let dibuat = repo.create_jadwal(body.tahun, &body.tanggal_bayar, body.keterangan.as_deref(), &sekarang()).await?;
    let baris = svc::bangun_penerima(&st.db, &body.tanggal_bayar).await?;
    repo.ganti_penerima(dibuat.id, &baris).await?;
    audit::catat(&AuditRepository::new(st.db.clone()), Some(&user), "BUAT", "thr", Some(dibuat.id),
        format!("Membuat jadwal THR {} (bayar {}), {} penerima", dibuat.tahun, dibuat.tanggal_bayar, baris.len())).await;
    Ok(Json(respons(&st, &dibuat).await))
}

pub async fn hitung_ulang(State(st): State<AppState>, user: AuthUser, Path(raw): Path<String>) -> AppResult<Json<JadwalThrResponse>> {
    wajib_hr_manajer(&user)?;
    let id = validasi::parse_id(&raw, "id jadwal THR")?;
    let repo = ThrRepository::new(st.db.clone());
    let j = repo.find_jadwal(id).await?.ok_or_else(|| AppError::not_found("jadwal THR tidak ditemukan"))?;
    if j.status != "RENCANA" {
        return Err(AppError::bad("jadwal yang sudah TERBAYAR tidak dapat dihitung ulang"));
    }
    let baris = svc::bangun_penerima(&st.db, &j.tanggal_bayar).await?;
    repo.ganti_penerima(id, &baris).await?;
    audit::catat(&AuditRepository::new(st.db.clone()), Some(&user), "HITUNG_ULANG", "thr", Some(id),
        format!("Hitung ulang penerima THR {}: {} penerima", j.tahun, baris.len())).await;
    Ok(Json(respons(&st, &j).await))
}

pub async fn update_status(State(st): State<AppState>, user: AuthUser, Path(raw): Path<String>, ValidJson(body): ValidJson<StatusJadwalInput>) -> AppResult<Json<JadwalThrResponse>> {
    wajib_hr_manajer(&user)?;
    let id = validasi::parse_id(&raw, "id jadwal THR")?;
    validasi::validasi_status_terbayar(&body.status, "status")?;
    let repo = ThrRepository::new(st.db.clone());
    let j = repo.find_jadwal(id).await?.ok_or_else(|| AppError::not_found("jadwal THR tidak ditemukan"))?;
    if j.status == body.status {
        return Err(AppError::bad(format!("jadwal sudah berstatus {}", j.status)));
    }
    let diubah = repo.set_status(id, &body.status, &sekarang()).await?
        .ok_or_else(|| AppError::not_found("jadwal THR tidak ditemukan"))?;
    audit::catat(&AuditRepository::new(st.db.clone()), Some(&user), "STATUS", "thr", Some(id),
        format!("Jadwal THR {} -> {}", j.tahun, body.status)).await;
    Ok(Json(respons(&st, &diubah).await))
}

pub async fn hapus_tidak_didukung() -> axum::response::Response {
    use axum::response::IntoResponse;
    AppError::bad("jadwal THR tidak dihapus; ubah statusnya").into_response()
}
