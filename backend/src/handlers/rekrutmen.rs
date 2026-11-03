use crate::auth::AuthUser;
use crate::error::{require_email, require_non_empty, AppError, AppResult};
use crate::models::{KandidatInput, KandidatResponse, LowonganInput, LowonganResponse, TahapInput};
use crate::repositories::{KandidatRepository, LowonganRepository};
use crate::AppState;
use axum::{extract::{Path, Query, State}, Json};
use serde::Deserialize;

pub async fn list_lowongan(State(st): State<AppState>, _u: AuthUser) -> AppResult<Json<Vec<LowonganResponse>>> {
    let repo = LowonganRepository::new(st.db.clone());
    let kandidat = KandidatRepository::new(st.db.clone());
    let mut out = Vec::new();
    for l in repo.list().await? {
        let jumlah = kandidat.count_by_lowongan(l.id).await? as i64;
        out.push(LowonganResponse { id: l.id, posisi: l.posisi, divisi: l.divisi, penempatan: l.penempatan, status: l.status, jumlah_kandidat: jumlah });
    }
    Ok(Json(out))
}
pub async fn create_lowongan(State(st): State<AppState>, _u: AuthUser, Json(body): Json<LowonganInput>) -> AppResult<Json<LowonganResponse>> {
    require_non_empty(&body.posisi, "posisi")?;
    require_non_empty(&body.divisi, "divisi")?;
    let repo = LowonganRepository::new(st.db.clone());
    let l = repo.create(&body).await?;
    Ok(Json(LowonganResponse { id: l.id, posisi: l.posisi, divisi: l.divisi, penempatan: l.penempatan, status: l.status, jumlah_kandidat: 0 }))
}

#[derive(Deserialize)]
pub struct KandidatQuery { pub lowongan_id: Option<i32> }

async fn kandidat_resp(st: &AppState, k: crate::entities::kandidat::Model) -> KandidatResponse {
    let posisi = LowonganRepository::new(st.db.clone()).find_by_id(k.lowongan_id).await.ok().flatten().map(|l| l.posisi).unwrap_or_default();
    KandidatResponse { id: k.id, nama: k.nama, email: k.email, telepon: k.telepon, lowongan_id: k.lowongan_id, posisi, tahap: k.tahap, waktu_wawancara: k.waktu_wawancara }
}
pub async fn list_kandidat(State(st): State<AppState>, _u: AuthUser, Query(q): Query<KandidatQuery>) -> AppResult<Json<Vec<KandidatResponse>>> {
    let repo = KandidatRepository::new(st.db.clone());
    let mut out = Vec::new();
    for k in repo.list(q.lowongan_id).await? { out.push(kandidat_resp(&st, k).await); }
    Ok(Json(out))
}
pub async fn create_kandidat(State(st): State<AppState>, _u: AuthUser, Json(body): Json<KandidatInput>) -> AppResult<Json<KandidatResponse>> {
    require_non_empty(&body.nama, "nama")?;
    require_email(&body.email)?;
    LowonganRepository::new(st.db.clone()).find_by_id(body.lowongan_id).await?
        .ok_or_else(|| AppError::not_found("lowongan tidak ditemukan"))?;
    let repo = KandidatRepository::new(st.db.clone());
    let k = repo.create(&body).await?;
    Ok(Json(kandidat_resp(&st, k).await))
}
pub async fn update_tahap(State(st): State<AppState>, _u: AuthUser, Path(id): Path<i32>, Json(body): Json<TahapInput>) -> AppResult<Json<KandidatResponse>> {
    const TAHAP: [&str; 6] = ["Melamar", "Screening", "Wawancara", "Offering", "Diterima", "Ditolak"];
    if !TAHAP.contains(&body.tahap.as_str()) { return Err(AppError::bad("tahap tidak valid")); }
    let repo = KandidatRepository::new(st.db.clone());
    let k = repo.update_tahap(id, &body.tahap).await?.ok_or_else(|| AppError::not_found("kandidat tidak ditemukan"))?;
    Ok(Json(kandidat_resp(&st, k).await))
}
