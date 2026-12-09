//! PELATIHAN & SERTIFIKASI (migrasi 021). CRUD Admin HR & Manajer;
//! peran Karyawan hanya melihat pelatihannya sendiri (self-service).
//! Sertifikat fisik lewat sistem dokumen (pemilik PELATIHAN).
use crate::auth::AuthUser;
use crate::error::{AppError, AppResult, ValidJson, ValidQuery};
use crate::models::{PelatihanInput, PelatihanResponse};
use crate::repositories::{AuditRepository, KaryawanRepository, PelatihanRepository};
use crate::services::{audit, pelatihan as svc, validasi};
use crate::AppState;
use axum::{extract::{Path, State}, Json};
use chrono::Local;
use serde::Deserialize;

fn sekarang() -> String { Local::now().format("%Y-%m-%dT%H:%M:%S").to_string() }

fn wajib_hr_manajer(user: &AuthUser) -> AppResult<()> {
    if user.peran != "Admin HR" && user.peran != "Manajer" {
        return Err(AppError::Forbidden("hanya Admin HR atau Manajer yang boleh mengelola pelatihan".into()));
    }
    Ok(())
}

#[derive(Deserialize)]
pub struct ListQuery { pub karyawan_id: Option<i32> }

pub async fn list(State(st): State<AppState>, user: AuthUser, ValidQuery(q): ValidQuery<ListQuery>) -> AppResult<Json<Vec<PelatihanResponse>>> {
    let filter = if user.peran == "Karyawan" { user.karyawan_id } else { q.karyawan_id };
    let repo = PelatihanRepository::new(st.db.clone());
    let krepo = KaryawanRepository::new(st.db.clone());
    let today = Local::now().date_naive();
    let mut out = Vec::new();
    for p in repo.list(filter).await? {
        let k = krepo.find_by_id(p.karyawan_id).await?;
        out.push(svc::pelatihan_response(&p, k.as_ref(), today));
    }
    Ok(Json(out))
}

async fn simpan(st: &AppState, body: &PelatihanInput) -> AppResult<()> {
    validasi::validasi_pelatihan(body)?;
    if KaryawanRepository::new(st.db.clone()).find_by_id(body.karyawan_id).await?.is_none() {
        return Err(AppError::not_found("karyawan tidak ditemukan"));
    }
    Ok(())
}

fn berlaku(body: &PelatihanInput) -> Option<&str> {
    body.berlaku_sampai.as_deref().filter(|s| !s.is_empty())
}

pub async fn create(State(st): State<AppState>, user: AuthUser, ValidJson(body): ValidJson<PelatihanInput>) -> AppResult<Json<PelatihanResponse>> {
    wajib_hr_manajer(&user)?;
    simpan(&st, &body).await?;
    let dibuat = PelatihanRepository::new(st.db.clone()).create(
        body.karyawan_id, body.nama_pelatihan.trim(), body.penyelenggara.trim(),
        &body.tanggal_mulai, &body.tanggal_selesai,
        body.nomor_sertifikat.as_deref(), berlaku(&body), body.keterangan.as_deref(), &sekarang(),
    ).await?;
    audit::catat(&AuditRepository::new(st.db.clone()), Some(&user), "BUAT", "pelatihan", Some(dibuat.id),
        format!("Pelatihan \"{}\" untuk karyawan #{}", dibuat.nama_pelatihan, dibuat.karyawan_id)).await;
    let k = KaryawanRepository::new(st.db.clone()).find_by_id(dibuat.karyawan_id).await?;
    Ok(Json(svc::pelatihan_response(&dibuat, k.as_ref(), Local::now().date_naive())))
}

pub async fn update(State(st): State<AppState>, user: AuthUser, Path(raw): Path<String>, ValidJson(body): ValidJson<PelatihanInput>) -> AppResult<Json<PelatihanResponse>> {
    wajib_hr_manajer(&user)?;
    let id = validasi::parse_id(&raw, "id pelatihan")?;
    simpan(&st, &body).await?;
    let diubah = PelatihanRepository::new(st.db.clone()).update(
        id, body.nama_pelatihan.trim(), body.penyelenggara.trim(),
        &body.tanggal_mulai, &body.tanggal_selesai,
        body.nomor_sertifikat.as_deref(), berlaku(&body), body.keterangan.as_deref(), &sekarang(),
    ).await?.ok_or_else(|| AppError::not_found("pelatihan tidak ditemukan"))?;
    audit::catat(&AuditRepository::new(st.db.clone()), Some(&user), "UBAH", "pelatihan", Some(diubah.id),
        format!("Mengubah pelatihan \"{}\"", diubah.nama_pelatihan)).await;
    let k = KaryawanRepository::new(st.db.clone()).find_by_id(diubah.karyawan_id).await?;
    Ok(Json(svc::pelatihan_response(&diubah, k.as_ref(), Local::now().date_naive())))
}

pub async fn hapus_tidak_didukung() -> axum::response::Response {
    use axum::response::IntoResponse;
    AppError::bad("pelatihan tidak dihapus dari riwayat; perbaiki datanya bila keliru").into_response()
}
