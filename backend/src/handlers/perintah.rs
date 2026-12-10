//! PERINTAH LEMBUR / SPL digital (migrasi 024): perintah tertulis
//! dari perusahaan agar seorang karyawan lembur pada satu tanggal.
//! Dibuat oleh Admin HR, Manajer, atau akun atasan langsung
//! karyawan itu. Perintah tidak dihapus: status AKTIF ->
//! TERPAKAI (pengajuan tertaut mencapai status akhir) /
//! DIBATALKAN. Keberlakuan mode perusahaan diatur parameter
//! lembur.mode (lihat handlers::lembur).
use crate::auth::AuthUser;
use crate::error::{AppError, AppResult, ValidJson, ValidQuery};
use crate::handlers::nama_karyawan;
use crate::models::{PerintahLemburInput, PerintahLemburResponse, StatusInput};
use crate::repositories::{KaryawanRepository, PerintahLemburRepository};
use crate::services::{lembur as svc, parameter as svc_param, persetujuan, validasi};
use crate::AppState;
use axum::{extract::{Path, State}, Json};
use chrono::Local;
use serde::Deserialize;

#[derive(Deserialize)]
pub struct ListQuery { pub karyawan_id: Option<i32>, pub status: Option<String> }

fn sekarang() -> String { Local::now().format("%Y-%m-%dT%H:%M:%S").to_string() }

async fn resp(st: &AppState, p: crate::entities::perintah_lembur::Model) -> PerintahLemburResponse {
    let nama = nama_karyawan(st, p.karyawan_id).await;
    let divisi = KaryawanRepository::new(st.db.clone()).find_by_id(p.karyawan_id).await.ok().flatten().map(|k| k.divisi).unwrap_or_default();
    PerintahLemburResponse {
        id: p.id, karyawan_id: p.karyawan_id, karyawan_nama: nama, divisi,
        tanggal: p.tanggal, jam_mulai_rencana: p.jam_mulai_rencana,
        jam_selesai_rencana: p.jam_selesai_rencana, tugas: p.tugas,
        dibuat_oleh_id: p.dibuat_oleh_id, dibuat_oleh_nama: p.dibuat_oleh_nama,
        status: p.status, dibuat_pada: p.dibuat_pada,
    }
}

/// Siapa yang boleh membuat perintah untuk karyawan ini: peran HR
/// (Admin HR/Manajer) atau akun yang tertaut ke atasan langsungnya.
fn boleh_buat(user: &AuthUser, atasan_id: Option<i32>) -> bool {
    persetujuan::peran_hr(user) || (atasan_id.is_some() && user.karyawan_id == atasan_id)
}

pub async fn list(State(st): State<AppState>, user: AuthUser, ValidQuery(q): ValidQuery<ListQuery>) -> AppResult<Json<Vec<PerintahLemburResponse>>> {
    if let Some(k) = q.karyawan_id { validasi::validasi_id(k, "karyawan_id")?; }
    if let Some(s) = &q.status {
        if !s.is_empty() && !["AKTIF", "TERPAKAI", "DIBATALKAN"].contains(&s.as_str()) {
            return Err(AppError::bad("status perintah tidak dikenal; gunakan AKTIF, TERPAKAI, atau DIBATALKAN"));
        }
    }
    // Self-service: peran Karyawan hanya melihat perintah untuk dirinya.
    let filter = if user.peran == "Karyawan" { user.karyawan_id } else { q.karyawan_id };
    let repo = PerintahLemburRepository::new(st.db.clone());
    let mut out = Vec::new();
    for p in repo.list(filter, q.status.as_deref()).await? {
        out.push(resp(&st, p).await);
    }
    Ok(Json(out))
}

pub async fn create(State(st): State<AppState>, user: AuthUser, ValidJson(body): ValidJson<PerintahLemburInput>) -> AppResult<Json<PerintahLemburResponse>> {
    validasi::validasi_perintah_lembur(&body)?;
    let k = KaryawanRepository::new(st.db.clone()).find_by_id(body.karyawan_id).await?
        .ok_or_else(|| AppError::not_found("karyawan tidak ditemukan"))?;
    if k.status == "Nonaktif" {
        return Err(AppError::bad("karyawan berstatus Nonaktif tidak dapat diberi perintah lembur"));
    }
    if !boleh_buat(&user, k.atasan_id) {
        return Err(AppError::Forbidden("hanya Admin HR, Manajer, atau atasan langsung karyawan yang boleh membuat perintah lembur".into()));
    }
    // Perintah ikut diperiksa terhadap batas jam hari kerja
    // (durasi rencana perintah dihitung sebagai durasi baru).
    let konteks = svc_param::konteks_lembur(&st.db, &body.tanggal).await?;
    let durasi_jam = svc::durasi_jam(&body.jam_mulai, &body.jam_selesai)
        .ok_or_else(|| AppError::bad("jam_mulai/jam_selesai tidak valid"))?;
    crate::handlers::lembur::cek_batas_jam(&st, k.id, &body.tanggal, durasi_jam, &konteks).await?;
    let repo = PerintahLemburRepository::new(st.db.clone());
    let p = repo.create(
        k.id, &body.tanggal, &body.jam_mulai, &body.jam_selesai,
        body.tugas.as_deref().unwrap_or(""), Some(user.id), Some(&user.nama), &sekarang(),
    ).await?;
    crate::services::audit::catat(&crate::repositories::AuditRepository::new(st.db.clone()), Some(&user),
        "BUAT", "perintah_lembur", Some(p.id),
        format!("Perintah lembur #{} untuk {} pada {} ({}-{}) dibuat oleh {}", p.id, k.nama, p.tanggal, p.jam_mulai_rencana, p.jam_selesai_rencana, user.nama)).await;
    Ok(Json(resp(&st, p).await))
}

/// PUT /perintah-lembur/:id/status — satu-satunya perubahan status
/// manual adalah pembatalan perintah yang masih AKTIF, oleh
/// pembuatnya, atasan langsung karyawan, atau peran HR.
pub async fn update_status(State(st): State<AppState>, user: AuthUser, Path(raw): Path<String>, ValidJson(body): ValidJson<StatusInput>) -> AppResult<Json<PerintahLemburResponse>> {
    let id = validasi::parse_id(&raw, "id perintah lembur")?;
    if body.status != "Dibatalkan" {
        return Err(AppError::bad("status perintah hanya dapat diubah menjadi Dibatalkan; status TERPAKAI diisi sistem saat pengajuan tertaut mencapai status akhir"));
    }
    let repo = PerintahLemburRepository::new(st.db.clone());
    let existing = repo.find_by_id(id).await?
        .ok_or_else(|| AppError::not_found("perintah lembur tidak ditemukan"))?;
    if existing.status != "AKTIF" {
        return Err(AppError::bad("perintah lembur ini sudah tidak aktif dan tidak dapat dibatalkan"));
    }
    let k = KaryawanRepository::new(st.db.clone()).find_by_id(existing.karyawan_id).await?;
    let atasan_id = k.as_ref().and_then(|k| k.atasan_id);
    let pembuat = existing.dibuat_oleh_id == Some(user.id);
    if !pembuat && !boleh_buat(&user, atasan_id) {
        return Err(AppError::Forbidden("hanya pembuat perintah, atasan langsung, atau Admin HR/Manajer yang boleh membatalkan perintah ini".into()));
    }
    let p = repo.update_status(id, "DIBATALKAN", &sekarang()).await?
        .ok_or_else(|| AppError::not_found("perintah lembur tidak ditemukan"))?;
    crate::services::audit::catat(&crate::repositories::AuditRepository::new(st.db.clone()), Some(&user),
        "BATALKAN", "perintah_lembur", Some(p.id),
        format!("Perintah lembur #{} dibatalkan oleh {}", p.id, user.nama)).await;
    Ok(Json(resp(&st, p).await))
}
