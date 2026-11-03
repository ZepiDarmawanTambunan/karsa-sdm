use crate::auth::AuthUser;
use crate::error::{require_non_empty, AppError, AppResult};
use crate::handlers::nama_karyawan;
use crate::models::{GenerateInput, PayrollResponse, StatusInput};
use crate::repositories::{KaryawanRepository, PayrollRepository};
use crate::services::payroll::hitung_payroll;
use crate::AppState;
use axum::{extract::{Path, Query, State}, Json};
use serde::Deserialize;

#[derive(Deserialize)]
pub struct ListQuery { pub periode: Option<String> }

async fn resp(st: &AppState, p: crate::entities::payroll::Model) -> PayrollResponse {
    let divisi = KaryawanRepository::new(st.db.clone()).find_by_id(p.karyawan_id).await.ok().flatten().map(|k| k.divisi).unwrap_or_default();
    PayrollResponse {
        karyawan_nama: nama_karyawan(&st, p.karyawan_id).await, divisi,
        id: p.id, karyawan_id: p.karyawan_id, periode: p.periode, gaji_pokok: p.gaji_pokok,
        tunjangan: p.tunjangan, bpjs_kesehatan: p.bpjs_kesehatan, bpjs_ketenagakerjaan: p.bpjs_ketenagakerjaan,
        pph21: p.pph21, gaji_bersih: p.gaji_bersih, status: p.status,
    }
}

pub async fn list(State(st): State<AppState>, _u: AuthUser, Query(q): Query<ListQuery>) -> AppResult<Json<Vec<PayrollResponse>>> {
    let repo = PayrollRepository::new(st.db.clone());
    let mut out = Vec::new();
    for p in repo.list(q.periode.as_deref()).await? { out.push(resp(&st, p).await); }
    Ok(Json(out))
}

/// Buat payroll untuk semua karyawan Aktif pada periode tsb (lewati yang sudah ada).
pub async fn generate(State(st): State<AppState>, _u: AuthUser, Json(body): Json<GenerateInput>) -> AppResult<Json<Vec<PayrollResponse>>> {
    require_non_empty(&body.periode, "periode")?;
    let repo = PayrollRepository::new(st.db.clone());
    let aktif = KaryawanRepository::new(st.db.clone()).list_aktif().await?;
    for k in &aktif {
        if repo.exists(k.id, &body.periode).await? { continue; }
        let h = hitung_payroll(k.gaji_pokok);
        repo.create(k.id, &body.periode, k.gaji_pokok, h.tunjangan, h.bpjs_kesehatan, h.bpjs_ketenagakerjaan, h.pph21, h.gaji_bersih).await?;
    }
    let mut out = Vec::new();
    for p in repo.list(Some(&body.periode)).await? { out.push(resp(&st, p).await); }
    Ok(Json(out))
}

pub async fn update_status(State(st): State<AppState>, _u: AuthUser, Path(id): Path<i32>, Json(body): Json<StatusInput>) -> AppResult<Json<PayrollResponse>> {
    if !["Proses", "Terbayar"].contains(&body.status.as_str()) {
        return Err(AppError::bad("status harus Proses/Terbayar"));
    }
    let repo = PayrollRepository::new(st.db.clone());
    let p = repo.update_status(id, &body.status).await?.ok_or_else(|| AppError::not_found("payroll tidak ditemukan"))?;
    Ok(Json(resp(&st, p).await))
}
