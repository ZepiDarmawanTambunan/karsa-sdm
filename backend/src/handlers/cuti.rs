use crate::auth::AuthUser;
use crate::error::{require_non_empty, AppError, AppResult};
use crate::handlers::nama_karyawan;
use crate::models::{CutiInput, CutiResponse, StatusInput};
use crate::repositories::{CutiRepository, KaryawanRepository};
use crate::AppState;
use axum::{extract::{Path, Query, State}, http::{header, StatusCode}, response::IntoResponse, Json};
use serde::Deserialize;

#[derive(Deserialize)]
pub struct ListQuery { pub status: Option<String> }

async fn resp(st: &AppState, c: crate::entities::cuti::Model) -> CutiResponse {
    CutiResponse {
        karyawan_nama: nama_karyawan(&st, c.karyawan_id).await,
        id: c.id, karyawan_id: c.karyawan_id, jenis: c.jenis, tanggal_mulai: c.tanggal_mulai,
        tanggal_selesai: c.tanggal_selesai, alasan: c.alasan, status: c.status,
    }
}

pub async fn list(State(st): State<AppState>, _u: AuthUser, Query(q): Query<ListQuery>) -> AppResult<Json<Vec<CutiResponse>>> {
    let repo = CutiRepository::new(st.db.clone());
    let mut out = Vec::new();
    for c in repo.list(q.status.as_deref()).await? { out.push(resp(&st, c).await); }
    Ok(Json(out))
}

pub async fn create(State(st): State<AppState>, _u: AuthUser, Json(body): Json<CutiInput>) -> AppResult<Json<CutiResponse>> {
    require_non_empty(&body.jenis, "jenis")?;
    require_non_empty(&body.tanggal_mulai, "tanggal_mulai")?;
    require_non_empty(&body.tanggal_selesai, "tanggal_selesai")?;
    KaryawanRepository::new(st.db.clone()).find_by_id(body.karyawan_id).await?
        .ok_or_else(|| AppError::not_found("karyawan tidak ditemukan"))?;
    let repo = CutiRepository::new(st.db.clone());
    let c = repo.create(body.karyawan_id, &body.jenis, &body.tanggal_mulai, &body.tanggal_selesai, body.alasan.as_deref().unwrap_or("")).await?;
    Ok(Json(resp(&st, c).await))
}

/// Hanya Admin HR / Manajer yang boleh mengubah status cuti (403 untuk Karyawan).
pub async fn update_status(State(st): State<AppState>, user: AuthUser, Path(id): Path<i32>, Json(body): Json<StatusInput>) -> AppResult<Json<CutiResponse>> {
    if user.peran != "Admin HR" && user.peran != "Manajer" {
        return Err(AppError::Forbidden("hanya Admin HR atau Manajer yang boleh mengubah status cuti".into()));
    }
    if !["Menunggu", "Disetujui", "Ditolak"].contains(&body.status.as_str()) {
        return Err(AppError::bad("status harus Menunggu/Disetujui/Ditolak"));
    }
    let repo = CutiRepository::new(st.db.clone());
    let c = repo.update_status(id, &body.status).await?.ok_or_else(|| AppError::not_found("cuti tidak ditemukan"))?;
    Ok(Json(resp(&st, c).await))
}

fn csv_escape(s: &str) -> String {
    if s.contains(',') || s.contains('"') || s.contains('\n') { format!("\"{}\"", s.replace('"', "\"\"")) } else { s.to_string() }
}

/// Export CSV — rute ini didaftarkan SEBELUM /cuti/:id agar tidak bentrok.
pub async fn export(State(st): State<AppState>, _u: AuthUser) -> AppResult<impl IntoResponse> {
    let repo = CutiRepository::new(st.db.clone());
    let mut csv = String::from("id,karyawan_id,karyawan_nama,jenis,tanggal_mulai,tanggal_selesai,alasan,status\n");
    for c in repo.list(None).await? {
        let nama = nama_karyawan(&st, c.karyawan_id).await;
        csv.push_str(&format!("{},{},{},{},{},{},{},{}\n",
            c.id, c.karyawan_id, csv_escape(&nama), csv_escape(&c.jenis), c.tanggal_mulai, c.tanggal_selesai, csv_escape(&c.alasan), c.status));
    }
    Ok((StatusCode::OK, [(header::CONTENT_TYPE, "text/csv; charset=utf-8")], csv))
}
