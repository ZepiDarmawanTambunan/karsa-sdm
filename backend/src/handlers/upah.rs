//! UPAH MINIMUM (migrasi 014): master data UMP/UMK per wilayah &
//! tahun. CRUD khusus Admin HR; baris dinonaktifkan, tidak
//! dihapus. Resolusi untuk karyawan: UMK kabupaten/kota
//! didahulukan, fallback UMP provinsi (services::upah).
use crate::auth::AuthUser;
use crate::error::{AppError, AppResult, ValidJson, ValidQuery};
use crate::models::{AktifInput, PeringatanUmkItem, UpahMinimumInput, UpahMinimumResponse};
use crate::repositories::{AuditRepository, KaryawanRepository, UpahMinimumRepository};
use crate::services::{audit, upah as svc, validasi};
use crate::AppState;
use axum::{extract::{Path, State}, Json};
use chrono::Local;
use serde::Deserialize;

fn sekarang() -> String { Local::now().format("%Y-%m-%dT%H:%M:%S").to_string() }

fn wajib_admin(user: &AuthUser) -> AppResult<()> {
    if user.peran != "Admin HR" {
        return Err(AppError::Forbidden("hanya Admin HR yang boleh mengelola upah minimum".into()));
    }
    Ok(())
}

#[derive(Deserialize)]
pub struct ListQuery { pub tahun: Option<i32> }

pub async fn list(State(st): State<AppState>, _u: AuthUser, ValidQuery(q): ValidQuery<ListQuery>) -> AppResult<Json<Vec<UpahMinimumResponse>>> {
    let repo = UpahMinimumRepository::new(st.db.clone());
    Ok(Json(repo.list(q.tahun, false).await?))
}

/// Daftar provinsi dari baris aktif — pemilih provinsi form karyawan.
pub async fn provinsi(State(st): State<AppState>, _u: AuthUser) -> AppResult<Json<Vec<String>>> {
    let repo = UpahMinimumRepository::new(st.db.clone());
    Ok(Json(repo.list_provinsi().await?))
}

pub async fn create(State(st): State<AppState>, user: AuthUser, ValidJson(body): ValidJson<UpahMinimumInput>) -> AppResult<Json<UpahMinimumResponse>> {
    wajib_admin(&user)?;
    validasi::validasi_upah_minimum(&body)?;
    let provinsi = body.provinsi.trim().to_string();
    let kab = body.kabupaten_kota.as_ref().map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
    let repo = UpahMinimumRepository::new(st.db.clone());
    if repo.find_wilayah(&provinsi, kab.as_deref(), body.tahun).await?.is_some() {
        return Err(AppError::conflict(format!(
            "upah minimum {} tahun {} sudah ada; ubah baris yang ada",
            svc::wilayah_label(&provinsi, kab.as_deref()), body.tahun
        )));
    }
    let dibuat = repo.create(&provinsi, kab.as_deref(), body.tahun, body.nilai, &sekarang()).await?;
    audit::catat(&AuditRepository::new(st.db.clone()), Some(&user), "BUAT", "upah_minimum", Some(dibuat.id),
        format!("Menambah upah minimum {} tahun {} sebesar Rp{}", svc::wilayah_label(&provinsi, kab.as_deref()), body.tahun, body.nilai)).await;
    Ok(Json(dibuat))
}

pub async fn update(State(st): State<AppState>, user: AuthUser, Path(raw): Path<String>, ValidJson(body): ValidJson<UpahMinimumInput>) -> AppResult<Json<UpahMinimumResponse>> {
    wajib_admin(&user)?;
    let id = validasi::parse_id(&raw, "id upah minimum")?;
    validasi::validasi_upah_minimum(&body)?;
    let provinsi = body.provinsi.trim().to_string();
    let kab = body.kabupaten_kota.as_ref().map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
    let repo = UpahMinimumRepository::new(st.db.clone());
    repo.find_by_id(id).await?.ok_or_else(|| AppError::not_found("upah minimum tidak ditemukan"))?;
    if let Some(lain) = repo.find_wilayah(&provinsi, kab.as_deref(), body.tahun).await? {
        if lain.id != id {
            return Err(AppError::conflict(format!(
                "upah minimum {} tahun {} sudah ada; ubah baris yang ada",
                svc::wilayah_label(&provinsi, kab.as_deref()), body.tahun
            )));
        }
    }
    let diubah = repo.update(id, &provinsi, kab.as_deref(), body.tahun, body.nilai, &sekarang()).await?
        .ok_or_else(|| AppError::not_found("upah minimum tidak ditemukan"))?;
    audit::catat(&AuditRepository::new(st.db.clone()), Some(&user), "UBAH", "upah_minimum", Some(diubah.id),
        format!("Mengubah upah minimum {} tahun {} menjadi Rp{}", svc::wilayah_label(&provinsi, kab.as_deref()), body.tahun, body.nilai)).await;
    Ok(Json(diubah))
}

pub async fn update_status(State(st): State<AppState>, user: AuthUser, Path(raw): Path<String>, ValidJson(body): ValidJson<AktifInput>) -> AppResult<Json<UpahMinimumResponse>> {
    wajib_admin(&user)?;
    let id = validasi::parse_id(&raw, "id upah minimum")?;
    let repo = UpahMinimumRepository::new(st.db.clone());
    let diubah = repo.set_aktif(id, body.aktif, &sekarang()).await?
        .ok_or_else(|| AppError::not_found("upah minimum tidak ditemukan"))?;
    audit::catat(&AuditRepository::new(st.db.clone()), Some(&user), "STATUS", "upah_minimum", Some(diubah.id),
        format!("Mengubah status upah minimum {} tahun {} menjadi {}", svc::wilayah_label(&diubah.provinsi, diubah.kabupaten_kota.as_deref()), diubah.tahun, if body.aktif { "aktif" } else { "nonaktif" })).await;
    Ok(Json(diubah))
}

/// Karyawan Aktif yang gaji pokoknya di bawah upah minimum wilayah
/// & tahun berjalan — dasar lencana daftar karyawan & dashboard.
pub async fn peringatan(State(st): State<AppState>, _u: AuthUser) -> AppResult<Json<Vec<PeringatanUmkItem>>> {
    let tahun = svc::tahun_berjalan();
    let repo = UpahMinimumRepository::new(st.db.clone());
    let baris = repo.list(Some(tahun), true).await?;
    let karyawan = KaryawanRepository::new(st.db.clone()).list(None, None, None).await?;
    Ok(Json(svc::peringatan_dari(&karyawan, &baris, tahun)))
}

/// DELETE upah minimum secara eksplisit 405: master berelasi
/// dengan penilaian gaji — dinonaktifkan, tidak dihapus.
pub async fn hapus_tidak_didukung() -> axum::response::Response {
    use axum::response::IntoResponse;
    AppError::respons(axum::http::StatusCode::METHOD_NOT_ALLOWED, "METHOD_NOT_ALLOWED",
        "Upah minimum tidak dapat dihapus. Nonaktifkan barisnya lewat perubahan status aktif.")
        .into_response()
}
