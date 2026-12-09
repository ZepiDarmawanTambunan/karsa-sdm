//! KOMPONEN GAJI (migrasi 008, Rancangan Bab 4): definisi komponen
//! sebagai DATA + penugasan per karyawan dengan nilai override.
//! Definisi & penugasan tidak dihapus — dinonaktifkan (arsip).
//! Perubahan definisi/penugasan hanya Admin HR & Manajer; slip lama
//! tidak terpengaruh karena payroll menyimpan snapshot rincian.
use crate::auth::AuthUser;
use crate::error::{AppError, AppResult, ValidJson};
use crate::models::{AktifInput, KomponenGajiInput, KomponenGajiResponse, PenugasanKomponenInput, PenugasanKomponenResponse};
use crate::repositories::{KaryawanRepository, KomponenRepository};
use crate::services::validasi;
use crate::AppState;
use axum::{extract::{Path, State}, Json};
use chrono::Local;

fn hanya_hr_manajer(user: &AuthUser) -> AppResult<()> {
    if user.peran != "Admin HR" && user.peran != "Manajer" {
        return Err(AppError::Forbidden("hanya Admin HR atau Manajer yang boleh mengelola komponen gaji".into()));
    }
    Ok(())
}

fn sekarang() -> String { Local::now().format("%Y-%m-%dT%H:%M:%S").to_string() }

pub async fn list(State(st): State<AppState>, _u: AuthUser) -> AppResult<Json<Vec<KomponenGajiResponse>>> {
    let repo = KomponenRepository::new(st.db.clone());
    Ok(Json(repo.list(false).await?))
}

pub async fn create(State(st): State<AppState>, user: AuthUser, ValidJson(body): ValidJson<KomponenGajiInput>) -> AppResult<Json<KomponenGajiResponse>> {
    hanya_hr_manajer(&user)?;
    validasi::validasi_komponen(&body)?;
    let repo = KomponenRepository::new(st.db.clone());
    if repo.find_by_nama(&body.nama).await?.is_some() {
        return Err(AppError::conflict("komponen gaji dengan nama itu sudah ada; gunakan nama lain atau aktifkan kembali yang lama"));
    }
    let dibuat = repo.create(&body, &sekarang()).await?;
    crate::services::audit::catat(&crate::repositories::AuditRepository::new(st.db.clone()), Some(&user),
        "BUAT", "komponen_gaji", Some(dibuat.id),
        format!("Membuat komponen gaji {} ({}/{})", dibuat.nama, dibuat.jenis, dibuat.basis)).await;
    Ok(Json(dibuat))
}

pub async fn update(State(st): State<AppState>, user: AuthUser, Path(raw): Path<String>, ValidJson(body): ValidJson<KomponenGajiInput>) -> AppResult<Json<KomponenGajiResponse>> {
    hanya_hr_manajer(&user)?;
    let id = validasi::parse_id(&raw, "id komponen")?;
    validasi::validasi_komponen(&body)?;
    let repo = KomponenRepository::new(st.db.clone());
    if let Some(lain) = repo.find_by_nama(&body.nama).await? {
        if lain.id != id {
            return Err(AppError::conflict("komponen gaji dengan nama itu sudah ada; gunakan nama lain"));
        }
    }
    let diubah = repo.update(id, &body).await?.ok_or_else(|| AppError::not_found("komponen gaji tidak ditemukan"))?;
    crate::services::audit::catat(&crate::repositories::AuditRepository::new(st.db.clone()), Some(&user),
        "UBAH", "komponen_gaji", Some(diubah.id),
        format!("Mengubah definisi komponen gaji {} ({}/{}, kena pajak {}, dasar BPJS {}, aktif {})",
            diubah.nama, diubah.jenis, diubah.basis, diubah.kena_pajak, diubah.masuk_dasar_bpjs, diubah.aktif)).await;
    Ok(Json(diubah))
}

pub async fn update_status(State(st): State<AppState>, user: AuthUser, Path(raw): Path<String>, ValidJson(body): ValidJson<AktifInput>) -> AppResult<Json<KomponenGajiResponse>> {
    hanya_hr_manajer(&user)?;
    let id = validasi::parse_id(&raw, "id komponen")?;
    let repo = KomponenRepository::new(st.db.clone());
    let diubah = repo.set_aktif(id, body.aktif).await?.ok_or_else(|| AppError::not_found("komponen gaji tidak ditemukan"))?;
    crate::services::audit::catat(&crate::repositories::AuditRepository::new(st.db.clone()), Some(&user),
        "STATUS", "komponen_gaji", Some(diubah.id),
        format!("Mengubah status komponen gaji {} menjadi {}", diubah.nama, if body.aktif { "aktif" } else { "nonaktif" })).await;
    Ok(Json(diubah))
}

/// DELETE komponen secara eksplisit 405: komponen yang berelasi
/// dengan riwayat payroll tidak dihapus — dinonaktifkan.
pub async fn hapus_tidak_didukung() -> axum::response::Response {
    use axum::response::IntoResponse;
    AppError::respons(axum::http::StatusCode::METHOD_NOT_ALLOWED, "METHOD_NOT_ALLOWED",
        "Komponen gaji tidak dapat dihapus. Nonaktifkan komponen lewat perubahan status aktif.")
        .into_response()
}

// ---------- Penugasan per karyawan ----------

async fn resp_penugasan(st: &AppState, t: crate::entities::karyawan_komponen::Model) -> PenugasanKomponenResponse {
    let def = KomponenRepository::new(st.db.clone()).find_by_id(t.komponen_id).await.ok().flatten();
    PenugasanKomponenResponse {
        id: t.id, karyawan_id: t.karyawan_id, komponen_id: t.komponen_id,
        komponen_nama: def.as_ref().map(|d| d.nama.clone()).unwrap_or_default(),
        jenis: def.as_ref().map(|d| d.jenis.clone()).unwrap_or_default(),
        basis: def.as_ref().map(|d| d.basis.clone()).unwrap_or_default(),
        nilai_persen: def.as_ref().and_then(|d| d.nilai_persen),
        nilai_nominal: def.as_ref().and_then(|d| d.nilai_nominal),
        nilai_persen_override: t.nilai_persen_override,
        nilai_nominal_override: t.nilai_nominal_override,
        kena_pajak: def.as_ref().map(|d| d.kena_pajak).unwrap_or(false),
        masuk_dasar_bpjs: def.as_ref().map(|d| d.masuk_dasar_bpjs).unwrap_or(false),
        tetap: def.as_ref().map(|d| d.tetap).unwrap_or(false),
        aktif: t.aktif,
    }
}

pub async fn list_penugasan(State(st): State<AppState>, _u: AuthUser, Path(raw): Path<String>) -> AppResult<Json<Vec<PenugasanKomponenResponse>>> {
    let kid = validasi::parse_id(&raw, "id karyawan")?;
    KaryawanRepository::new(st.db.clone()).find_by_id(kid).await?
        .ok_or_else(|| AppError::not_found("karyawan tidak ditemukan"))?;
    let repo = KomponenRepository::new(st.db.clone());
    let mut out = Vec::new();
    for t in repo.list_penugasan(kid).await? { out.push(resp_penugasan(&st, t).await); }
    Ok(Json(out))
}

pub async fn upsert_penugasan(State(st): State<AppState>, user: AuthUser, Path(raw): Path<String>, ValidJson(body): ValidJson<PenugasanKomponenInput>) -> AppResult<Json<PenugasanKomponenResponse>> {
    hanya_hr_manajer(&user)?;
    let kid = validasi::parse_id(&raw, "id karyawan")?;
    validasi::validasi_penugasan(&body)?;
    KaryawanRepository::new(st.db.clone()).find_by_id(kid).await?
        .ok_or_else(|| AppError::not_found("karyawan tidak ditemukan"))?;
    let repo = KomponenRepository::new(st.db.clone());
    repo.find_by_id(body.komponen_id).await?
        .ok_or_else(|| AppError::not_found("komponen gaji tidak ditemukan"))?;
    let t = repo.upsert_penugasan(kid, body.komponen_id, body.nilai_persen_override, body.nilai_nominal_override).await?;
    Ok(Json(resp_penugasan(&st, t).await))
}

pub async fn status_penugasan(State(st): State<AppState>, user: AuthUser, Path(raw): Path<String>, ValidJson(body): ValidJson<AktifInput>) -> AppResult<Json<PenugasanKomponenResponse>> {
    hanya_hr_manajer(&user)?;
    let id = validasi::parse_id(&raw, "id penugasan")?;
    let repo = KomponenRepository::new(st.db.clone());
    let t = repo.set_penugasan_aktif(id, body.aktif).await?
        .ok_or_else(|| AppError::not_found("penugasan komponen tidak ditemukan"))?;
    Ok(Json(resp_penugasan(&st, t).await))
}
