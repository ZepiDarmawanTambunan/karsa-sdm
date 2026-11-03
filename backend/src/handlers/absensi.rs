use crate::auth::AuthUser;
use crate::error::{AppError, AppResult};
use crate::handlers::nama_karyawan;
use crate::models::{AbsensiResponse, KaryawanIdInput, RekapItem};
use crate::repositories::{AbsensiRepository, KaryawanRepository};
use crate::AppState;
use axum::{extract::{Query, State}, Json};
use chrono::{Datelike, Duration, Local};
use serde::Deserialize;

#[derive(Deserialize)]
pub struct ListQuery { pub tanggal: Option<String>, pub karyawan_id: Option<i32> }

pub async fn list(State(st): State<AppState>, _u: AuthUser, Query(q): Query<ListQuery>) -> AppResult<Json<Vec<AbsensiResponse>>> {
    let repo = AbsensiRepository::new(st.db.clone());
    let rows = repo.list(q.tanggal.as_deref(), q.karyawan_id).await?;
    let mut out = Vec::new();
    for r in rows {
        out.push(AbsensiResponse {
            karyawan_nama: nama_karyawan(&st, r.karyawan_id).await,
            id: r.id, karyawan_id: r.karyawan_id, tanggal: r.tanggal, jam_masuk: r.jam_masuk,
            jam_keluar: r.jam_keluar, status: r.status, lembur_jam: r.lembur_jam,
        });
    }
    Ok(Json(out))
}

pub async fn checkin(State(st): State<AppState>, _u: AuthUser, Json(body): Json<KaryawanIdInput>) -> AppResult<Json<AbsensiResponse>> {
    let karyawan = KaryawanRepository::new(st.db.clone());
    karyawan.find_by_id(body.karyawan_id).await?.ok_or_else(|| AppError::not_found("karyawan tidak ditemukan"))?;
    let repo = AbsensiRepository::new(st.db.clone());
    let now = Local::now();
    let tanggal = now.format("%Y-%m-%d").to_string();
    let jam = now.format("%H:%M").to_string();
    if let Some(existing) = repo.find_by_karyawan_tanggal(body.karyawan_id, &tanggal).await? {
        return Ok(Json(AbsensiResponse {
            karyawan_nama: nama_karyawan(&st, existing.karyawan_id).await,
            id: existing.id, karyawan_id: existing.karyawan_id, tanggal: existing.tanggal,
            jam_masuk: existing.jam_masuk, jam_keluar: existing.jam_keluar, status: existing.status, lembur_jam: existing.lembur_jam,
        }));
    }
    // Terlambat bila check-in lewat pukul 08:00.
    let status = if jam.as_str() > "08:00" { "Terlambat" } else { "Hadir" };
    let r = repo.create(body.karyawan_id, &tanggal, Some(jam), None, status, 0.0).await?;
    Ok(Json(AbsensiResponse {
        karyawan_nama: nama_karyawan(&st, r.karyawan_id).await,
        id: r.id, karyawan_id: r.karyawan_id, tanggal: r.tanggal, jam_masuk: r.jam_masuk,
        jam_keluar: r.jam_keluar, status: r.status, lembur_jam: r.lembur_jam,
    }))
}

pub async fn checkout(State(st): State<AppState>, _u: AuthUser, Json(body): Json<KaryawanIdInput>) -> AppResult<Json<AbsensiResponse>> {
    let repo = AbsensiRepository::new(st.db.clone());
    let now = Local::now();
    let tanggal = now.format("%Y-%m-%d").to_string();
    let jam = now.format("%H:%M").to_string();
    let existing = repo.find_by_karyawan_tanggal(body.karyawan_id, &tanggal).await?
        .ok_or_else(|| AppError::not_found("absensi hari ini tidak ditemukan; lakukan check-in dulu"))?;
    let r = repo.checkout(existing.id, &jam).await?;
    Ok(Json(AbsensiResponse {
        karyawan_nama: nama_karyawan(&st, r.karyawan_id).await,
        id: r.id, karyawan_id: r.karyawan_id, tanggal: r.tanggal, jam_masuk: r.jam_masuk,
        jam_keluar: r.jam_keluar, status: r.status, lembur_jam: r.lembur_jam,
    }))
}

/// Ringkasan per status untuk minggu berjalan (Senin s/d hari ini).
pub async fn rekap(State(st): State<AppState>, _u: AuthUser) -> AppResult<Json<Vec<RekapItem>>> {
    let repo = AbsensiRepository::new(st.db.clone());
    let today = Local::now().date_naive();
    let senin = today - Duration::days(today.weekday().num_days_from_monday() as i64);
    let rows = repo.list_between(&senin.format("%Y-%m-%d").to_string(), &today.format("%Y-%m-%d").to_string()).await?;
    let mut out: Vec<RekapItem> = ["Hadir", "Terlambat", "Izin", "Alpa"].iter()
        .map(|s| RekapItem { status: s.to_string(), jumlah: rows.iter().filter(|r| r.status == *s).count() as i64 }).collect();
    out.retain(|_| true);
    Ok(Json(out))
}
