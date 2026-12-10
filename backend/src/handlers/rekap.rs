//! REKAP PPh TAHUNAN (gaya 1721-A1) — REKAP INTERNAL dari baris
//! payroll tersimpan. BUKAN formulir resmi DJP dan tidak terhubung
//! ke e-Bupot; label itu ditampilkan apa adanya di UI & CSV.
use crate::auth::AuthUser;
use crate::error::{AppError, AppResult, ValidQuery};
use crate::models::RekapPajakItem;
use crate::services::rekap as svc;
use crate::AppState;
use axum::{extract::State, http::{header, StatusCode}, response::IntoResponse, Json};
use serde::Deserialize;

#[derive(Deserialize)]
pub struct TahunQuery { pub tahun: Option<i32> }

fn tahun_valid(t: Option<i32>) -> AppResult<i32> {
    let t = t.unwrap_or_else(|| {
        use chrono::Datelike;
        chrono::Local::now().year()
    });
    if !(2000..=2100).contains(&t) {
        return Err(AppError::bad("tahun harus dalam rentang 2000-2100"));
    }
    Ok(t)
}

/// Rekap ini memuat penghasilan & PPh SEMUA karyawan — hanya
/// Admin HR / Manajer (peran Karyawan memakai Slip Saya untuk
/// datanya sendiri).
fn wajib_hr_manajer(user: &AuthUser) -> AppResult<()> {
    if user.peran != "Admin HR" && user.peran != "Manajer" {
        return Err(AppError::Forbidden("hanya Admin HR atau Manajer yang boleh melihat rekap pajak tahunan".into()));
    }
    Ok(())
}

pub async fn list(State(st): State<AppState>, user: AuthUser, ValidQuery(q): ValidQuery<TahunQuery>) -> AppResult<Json<Vec<RekapPajakItem>>> {
    wajib_hr_manajer(&user)?;
    let tahun = tahun_valid(q.tahun)?;
    Ok(Json(svc::rekap_tahun(&st.db, tahun).await?))
}

pub async fn export_csv(State(st): State<AppState>, user: AuthUser, ValidQuery(q): ValidQuery<TahunQuery>) -> AppResult<impl IntoResponse> {
    wajib_hr_manajer(&user)?;
    let tahun = tahun_valid(q.tahun)?;
    let items = svc::rekap_tahun(&st.db, tahun).await?;
    let csv = svc::rekap_csv(tahun, &items);
    Ok((StatusCode::OK,
        [(header::CONTENT_TYPE, "text/csv; charset=utf-8"),
         (header::CONTENT_DISPOSITION, "attachment; filename=\"rekap-pph-tahunan.csv\"")],
        csv))
}
