use crate::auth::AuthUser;
use crate::error::{AppError, AppResult, ValidJson, ValidQuery};
use crate::services::validasi;
use crate::models::{KandidatInput, KandidatResponse, LowonganInput, LowonganResponse, TahapInput};
use crate::repositories::{KandidatRepository, LowonganRepository};
use crate::AppState;
use axum::{extract::{Path, State}, Json};
use serde::Deserialize;

/// Rekrutmen adalah data HR — peran Karyawan tidak mengelola
/// lowongan/kandidat (daftar lowongan tetap dapat dibaca semua
/// peran untuk kebutuhan referensi internal).
fn wajib_hr_manajer(user: &AuthUser) -> AppResult<()> {
    if user.peran != "Admin HR" && user.peran != "Manajer" {
        return Err(AppError::Forbidden("hanya Admin HR atau Manajer yang boleh mengelola rekrutmen".into()));
    }
    Ok(())
}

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
pub async fn create_lowongan(State(st): State<AppState>, user: AuthUser, ValidJson(body): ValidJson<LowonganInput>) -> AppResult<Json<LowonganResponse>> {
    wajib_hr_manajer(&user)?;
    validasi::validasi_lowongan(&body)?;
    let repo = LowonganRepository::new(st.db.clone());
    let l = repo.create(&body).await?;
    Ok(Json(LowonganResponse { id: l.id, posisi: l.posisi, divisi: l.divisi, penempatan: l.penempatan, status: l.status, jumlah_kandidat: 0 }))
}

pub async fn update_lowongan(State(st): State<AppState>, user: AuthUser, Path(raw): Path<String>, ValidJson(body): ValidJson<LowonganInput>) -> AppResult<Json<LowonganResponse>> {
    wajib_hr_manajer(&user)?;
    let id = validasi::parse_id(&raw, "id lowongan")?;
    validasi::validasi_lowongan(&body)?;
    let repo = LowonganRepository::new(st.db.clone());
    let kandidat = KandidatRepository::new(st.db.clone());
    let l = repo.update(id, &body).await?.ok_or_else(|| AppError::not_found("lowongan tidak ditemukan"))?;
    let jumlah = kandidat.count_by_lowongan(l.id).await? as i64;
    Ok(Json(LowonganResponse { id: l.id, posisi: l.posisi, divisi: l.divisi, penempatan: l.penempatan, status: l.status, jumlah_kandidat: jumlah }))
}

#[derive(Deserialize)]
pub struct KandidatQuery { pub lowongan_id: Option<i32> }

async fn kandidat_resp(st: &AppState, k: crate::entities::kandidat::Model) -> KandidatResponse {
    // Posisi pada riwayat lamaran = SNAPSHOT judul lowongan saat melamar
    // (migrasi 002); fallback ke judul lowongan terkini hanya untuk baris
    // lama tanpa snapshot.
    let posisi = match &k.posisi_snapshot {
        Some(p) if !p.is_empty() => p.clone(),
        _ => LowonganRepository::new(st.db.clone()).find_by_id(k.lowongan_id).await.ok().flatten().map(|l| l.posisi).unwrap_or_default(),
    };
    KandidatResponse { id: k.id, nama: k.nama, email: k.email, telepon: k.telepon, lowongan_id: k.lowongan_id, posisi, tahap: k.tahap, waktu_wawancara: k.waktu_wawancara }
}
pub async fn list_kandidat(State(st): State<AppState>, _u: AuthUser, ValidQuery(q): ValidQuery<KandidatQuery>) -> AppResult<Json<Vec<KandidatResponse>>> {
    // Endpoint ini hanya punya filter lowongan_id (tidak ada param
    // tahap); id relasi bila diisi harus bilangan positif.
    if let Some(lid) = q.lowongan_id { validasi::validasi_id(lid, "lowongan_id")?; }
    let repo = KandidatRepository::new(st.db.clone());
    let mut out = Vec::new();
    for k in repo.list(q.lowongan_id).await? { out.push(kandidat_resp(&st, k).await); }
    Ok(Json(out))
}
pub async fn create_kandidat(State(st): State<AppState>, user: AuthUser, ValidJson(body): ValidJson<KandidatInput>) -> AppResult<Json<KandidatResponse>> {
    wajib_hr_manajer(&user)?;
    validasi::validasi_kandidat(&body)?;
    validasi::validasi_id(body.lowongan_id, "lowongan_id")?;
    let lowongan = LowonganRepository::new(st.db.clone()).find_by_id(body.lowongan_id).await?
        .ok_or_else(|| AppError::not_found("lowongan tidak ditemukan"))?;
    let repo = KandidatRepository::new(st.db.clone());
    let k = repo.create(&body, &lowongan.posisi).await?;
    Ok(Json(kandidat_resp(&st, k).await))
}
pub async fn update_tahap(State(st): State<AppState>, user: AuthUser, Path(raw): Path<String>, ValidJson(body): ValidJson<TahapInput>) -> AppResult<Json<KandidatResponse>> {
    wajib_hr_manajer(&user)?;
    let id = validasi::parse_id(&raw, "id kandidat")?;
    validasi::validasi_tahap(&body.tahap)?;
    let repo = KandidatRepository::new(st.db.clone());
    let k = repo.update_tahap(id, &body.tahap).await?.ok_or_else(|| AppError::not_found("kandidat tidak ditemukan"))?;
    Ok(Json(kandidat_resp(&st, k).await))
}
