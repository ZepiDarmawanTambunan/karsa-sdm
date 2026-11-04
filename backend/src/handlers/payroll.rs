use crate::auth::AuthUser;
use crate::error::{AppError, AppResult, ValidJson, ValidQuery};
use crate::services::validasi;
use crate::models::{GenerateInput, PayrollResponse, StatusInput};
use crate::repositories::{KaryawanRepository, PayrollRepository};
use crate::services::payroll::hitung_payroll;
use crate::AppState;
use axum::{extract::{Path, State}, Json};
use serde::Deserialize;

#[derive(Deserialize)]
pub struct ListQuery { pub periode: Option<String> }

async fn resp(st: &AppState, p: crate::entities::payroll::Model) -> PayrollResponse {
    // PENTING (snapshot, migrasi 002): slip payroll dibaca dari nilai yang
    // TERSIMPAN di baris payroll — nama/divisi/jabatan snapshot dan semua
    // komponen angka salinan. TIDAK dihitung ulang dan TIDAK diambil dari
    // data master karyawan saat ini. Fallback master hanya untuk baris
    // sangat lama yang snapshot-nya kosong.
    let master = KaryawanRepository::new(st.db.clone()).find_by_id(p.karyawan_id).await.ok().flatten();
    let ambil = |snap: &Option<String>, f: fn(&crate::entities::karyawan::Model) -> String| -> String {
        match snap { Some(v) if !v.is_empty() => v.clone(), _ => master.as_ref().map(f).unwrap_or_default() }
    };
    PayrollResponse {
        karyawan_nama: ambil(&p.nama_snapshot, |k| k.nama.clone()),
        divisi: ambil(&p.divisi_snapshot, |k| k.divisi.clone()),
        jabatan: ambil(&p.jabatan_snapshot, |k| k.jabatan.clone()),
        id: p.id, karyawan_id: p.karyawan_id, periode: p.periode, gaji_pokok: p.gaji_pokok,
        tunjangan: p.tunjangan, bpjs_kesehatan: p.bpjs_kesehatan, bpjs_ketenagakerjaan: p.bpjs_ketenagakerjaan,
        pph21: p.pph21, gaji_bersih: p.gaji_bersih, status: p.status,
    }
}

pub async fn list(State(st): State<AppState>, _u: AuthUser, ValidQuery(q): ValidQuery<ListQuery>) -> AppResult<Json<Vec<PayrollResponse>>> {
    if let Some(p) = &q.periode { if !p.is_empty() { validasi::validasi_periode(p, "periode")?; } }
    let repo = PayrollRepository::new(st.db.clone());
    let mut out = Vec::new();
    for p in repo.list(q.periode.as_deref()).await? { out.push(resp(&st, p).await); }
    Ok(Json(out))
}

/// Buat payroll untuk semua karyawan Aktif pada periode tsb (lewati yang sudah ada).
pub async fn generate(State(st): State<AppState>, _u: AuthUser, ValidJson(body): ValidJson<GenerateInput>) -> AppResult<Json<Vec<PayrollResponse>>> {
    validasi::validasi_generate_payroll(&body.periode)?;
    let repo = PayrollRepository::new(st.db.clone());
    let aktif = KaryawanRepository::new(st.db.clone()).list_aktif().await?;
    for k in &aktif {
        if repo.exists(k.id, &body.periode).await? { continue; }
        let h = hitung_payroll(k.gaji_pokok);
        repo.create(k.id, &body.periode, k.gaji_pokok, h.tunjangan, h.bpjs_kesehatan, h.bpjs_ketenagakerjaan, h.pph21, h.gaji_bersih, &k.nama, &k.divisi, &k.jabatan).await?;
    }
    let mut out = Vec::new();
    for p in repo.list(Some(&body.periode)).await? { out.push(resp(&st, p).await); }
    Ok(Json(out))
}

pub async fn update_status(State(st): State<AppState>, _u: AuthUser, Path(raw): Path<String>, ValidJson(body): ValidJson<StatusInput>) -> AppResult<Json<PayrollResponse>> {
    let id = validasi::parse_id(&raw, "id payroll")?;
    validasi::validasi_status_payroll(&body.status)?;
    let repo = PayrollRepository::new(st.db.clone());
    let p = repo.update_status(id, &body.status).await?.ok_or_else(|| AppError::not_found("payroll tidak ditemukan"))?;
    Ok(Json(resp(&st, p).await))
}
