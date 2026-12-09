//! RIWAYAT KARIER & SURAT PERINGATAN (migrasi 015), panel di
//! halaman karyawan. Admin HR & Manajer boleh mencatat; nilai
//! dari/ke riwayat adalah SNAPSHOT TEKS. SP tidak dihapus —
//! dicabut/diarsipkan lewat perubahan status.
use crate::auth::AuthUser;
use crate::error::{AppError, AppResult, ValidJson};
use crate::models::{KarierInput, KarierResponse, SpInput, SpResponse, SpStatusInput};
use crate::repositories::{AuditRepository, KarierRepository, KaryawanRepository};
use crate::services::{audit, karier as svc, validasi};
use crate::AppState;
use axum::{extract::{Path, State}, Json};
use chrono::Local;

fn sekarang() -> String { Local::now().format("%Y-%m-%dT%H:%M:%S").to_string() }
fn hari_ini() -> String { Local::now().format("%Y-%m-%d").to_string() }

fn wajib_hr_manajer(user: &AuthUser) -> AppResult<()> {
    if user.peran != "Admin HR" && user.peran != "Manajer" {
        return Err(AppError::Forbidden("hanya Admin HR atau Manajer yang boleh mengelola riwayat karier & surat peringatan".into()));
    }
    Ok(())
}

async fn pastikan_karyawan(st: &AppState, karyawan_id: i32) -> AppResult<crate::entities::karyawan::Model> {
    KaryawanRepository::new(st.db.clone()).find_by_id(karyawan_id).await?
        .ok_or_else(|| AppError::not_found("karyawan tidak ditemukan"))
}

fn teks(v: &Option<String>) -> Option<String> {
    v.as_ref().map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
}

// ---------- Riwayat karier ----------

pub async fn list_karier(State(st): State<AppState>, _u: AuthUser, Path(raw): Path<String>) -> AppResult<Json<Vec<KarierResponse>>> {
    let kid = validasi::parse_id(&raw, "id karyawan")?;
    let k = pastikan_karyawan(&st, kid).await?;
    let repo = KarierRepository::new(st.db.clone());
    let rows = repo.list_karier(kid).await?;
    Ok(Json(rows.iter().map(|m| svc::karier_response(m, &k.nama)).collect()))
}

pub async fn create_karier(State(st): State<AppState>, user: AuthUser, Path(raw): Path<String>, ValidJson(body): ValidJson<KarierInput>) -> AppResult<Json<KarierResponse>> {
    wajib_hr_manajer(&user)?;
    let kid = validasi::parse_id(&raw, "id karyawan")?;
    validasi::validasi_karier(&body)?;
    let k = pastikan_karyawan(&st, kid).await?;
    let repo = KarierRepository::new(st.db.clone());
    let dibuat = repo.create_karier(kid, &body.tanggal_efektif, &body.jenis,
        teks(&body.dari).as_deref(), teks(&body.ke).as_deref(), teks(&body.keterangan).as_deref(), &sekarang()).await?;
    audit::catat(&AuditRepository::new(st.db.clone()), Some(&user), "BUAT", "riwayat_karier", Some(dibuat.id),
        format!("Mencatat {} untuk {} efektif {}", body.jenis, k.nama, body.tanggal_efektif)).await;
    Ok(Json(svc::karier_response(&dibuat, &k.nama)))
}

pub async fn update_karier(State(st): State<AppState>, user: AuthUser, Path(raw): Path<(String, String)>, ValidJson(body): ValidJson<KarierInput>) -> AppResult<Json<KarierResponse>> {
    wajib_hr_manajer(&user)?;
    let kid = validasi::parse_id(&raw.0, "id karyawan")?;
    let id = validasi::parse_id(&raw.1, "id riwayat karier")?;
    validasi::validasi_karier(&body)?;
    let k = pastikan_karyawan(&st, kid).await?;
    let repo = KarierRepository::new(st.db.clone());
    repo.find_karier(id).await?.filter(|m| m.karyawan_id == kid)
        .ok_or_else(|| AppError::not_found("riwayat karier tidak ditemukan"))?;
    let diubah = repo.update_karier(id, &body.tanggal_efektif, &body.jenis,
        teks(&body.dari).as_deref(), teks(&body.ke).as_deref(), teks(&body.keterangan).as_deref(), &sekarang()).await?
        .ok_or_else(|| AppError::not_found("riwayat karier tidak ditemukan"))?;
    audit::catat(&AuditRepository::new(st.db.clone()), Some(&user), "UBAH", "riwayat_karier", Some(diubah.id),
        format!("Mengubah riwayat {} untuk {}", body.jenis, k.nama)).await;
    Ok(Json(svc::karier_response(&diubah, &k.nama)))
}

// ---------- Surat peringatan ----------

pub async fn list_sp(State(st): State<AppState>, _u: AuthUser, Path(raw): Path<String>) -> AppResult<Json<Vec<SpResponse>>> {
    let kid = validasi::parse_id(&raw, "id karyawan")?;
    let k = pastikan_karyawan(&st, kid).await?;
    let repo = KarierRepository::new(st.db.clone());
    let rows = repo.list_sp(kid).await?;
    let ini = hari_ini();
    Ok(Json(rows.iter().map(|m| svc::sp_response(m, &k.nama, &ini)).collect()))
}

/// Semua SP yang masih berlaku hari ini (widget dashboard juga
/// memakai data yang sama lewat services::dashboard).
pub async fn list_sp_berlaku(State(st): State<AppState>, _u: AuthUser) -> AppResult<Json<Vec<SpResponse>>> {
    let repo = KarierRepository::new(st.db.clone());
    let krepo = KaryawanRepository::new(st.db.clone());
    let ini = hari_ini();
    let mut out = Vec::new();
    for m in repo.list_sp_berlaku(&ini).await? {
        let nama = krepo.find_by_id(m.karyawan_id).await?.map(|k| k.nama).unwrap_or_default();
        out.push(svc::sp_response(&m, &nama, &ini));
    }
    Ok(Json(out))
}

pub async fn create_sp(State(st): State<AppState>, user: AuthUser, Path(raw): Path<String>, ValidJson(body): ValidJson<SpInput>) -> AppResult<Json<SpResponse>> {
    wajib_hr_manajer(&user)?;
    let kid = validasi::parse_id(&raw, "id karyawan")?;
    validasi::validasi_sp(&body)?;
    let k = pastikan_karyawan(&st, kid).await?;
    let repo = KarierRepository::new(st.db.clone());
    let dibuat = repo.create_sp(kid, &body.tingkat, &body.tanggal, &body.alasan, &body.berlaku_sampai, &sekarang()).await?;
    audit::catat(&AuditRepository::new(st.db.clone()), Some(&user), "BUAT", "surat_peringatan", Some(dibuat.id),
        format!("Menerbitkan {} untuk {} berlaku sampai {}", body.tingkat, k.nama, body.berlaku_sampai)).await;
    Ok(Json(svc::sp_response(&dibuat, &k.nama, &hari_ini())))
}

pub async fn update_sp(State(st): State<AppState>, user: AuthUser, Path(raw): Path<(String, String)>, ValidJson(body): ValidJson<SpInput>) -> AppResult<Json<SpResponse>> {
    wajib_hr_manajer(&user)?;
    let kid = validasi::parse_id(&raw.0, "id karyawan")?;
    let id = validasi::parse_id(&raw.1, "id surat peringatan")?;
    validasi::validasi_sp(&body)?;
    let k = pastikan_karyawan(&st, kid).await?;
    let repo = KarierRepository::new(st.db.clone());
    repo.find_sp(id).await?.filter(|m| m.karyawan_id == kid)
        .ok_or_else(|| AppError::not_found("surat peringatan tidak ditemukan"))?;
    let diubah = repo.update_sp(id, &body.tingkat, &body.tanggal, &body.alasan, &body.berlaku_sampai, &sekarang()).await?
        .ok_or_else(|| AppError::not_found("surat peringatan tidak ditemukan"))?;
    audit::catat(&AuditRepository::new(st.db.clone()), Some(&user), "UBAH", "surat_peringatan", Some(diubah.id),
        format!("Mengubah {} untuk {}", body.tingkat, k.nama)).await;
    Ok(Json(svc::sp_response(&diubah, &k.nama, &hari_ini())))
}

pub async fn update_status_sp(State(st): State<AppState>, user: AuthUser, Path(raw): Path<(String, String)>, ValidJson(body): ValidJson<SpStatusInput>) -> AppResult<Json<SpResponse>> {
    wajib_hr_manajer(&user)?;
    let kid = validasi::parse_id(&raw.0, "id karyawan")?;
    let id = validasi::parse_id(&raw.1, "id surat peringatan")?;
    validasi::validasi_status_sp(&body.status)?;
    let k = pastikan_karyawan(&st, kid).await?;
    let repo = KarierRepository::new(st.db.clone());
    repo.find_sp(id).await?.filter(|m| m.karyawan_id == kid)
        .ok_or_else(|| AppError::not_found("surat peringatan tidak ditemukan"))?;
    let diubah = repo.set_status_sp(id, &body.status, &sekarang()).await?
        .ok_or_else(|| AppError::not_found("surat peringatan tidak ditemukan"))?;
    audit::catat(&AuditRepository::new(st.db.clone()), Some(&user), "STATUS", "surat_peringatan", Some(diubah.id),
        format!("Mengubah status {} {} menjadi {}", diubah.tingkat, k.nama, body.status)).await;
    Ok(Json(svc::sp_response(&diubah, &k.nama, &hari_ini())))
}

/// DELETE riwayat/SP secara eksplisit 405: keduanya dokumen
/// riwayat — SP dicabut/diarsipkan, riwayat karier dikoreksi
/// lewat PUT, bukan dihapus.
pub async fn hapus_tidak_didukung() -> axum::response::Response {
    use axum::response::IntoResponse;
    AppError::respons(axum::http::StatusCode::METHOD_NOT_ALLOWED, "METHOD_NOT_ALLOWED",
        "Riwayat karier & surat peringatan tidak dapat dihapus. Surat peringatan dapat dicabut atau diarsipkan lewat perubahan status.")
        .into_response()
}
