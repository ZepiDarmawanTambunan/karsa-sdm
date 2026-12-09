//! PESANGON (migrasi 020, PP 35/2021).
//!
//! Referensi (pita masa kerja + alasan PHK & pengalinya) adalah
//! DATA yang bisa dilihat dari UI. Kalkulator: POST /pesangon/hitung
//! menghitung tanpa menyimpan; POST /pesangon menyimpan catatan
//! dengan snapshot penuh. Status RENCANA / TERBAYAR; tanpa hapus.
use crate::auth::AuthUser;
use crate::error::{AppError, AppResult, ValidJson, ValidQuery};
use crate::models::{PesangonHitungInput, PesangonHitungResponse, PesangonResponse, ReferensiPesangonResponse, StatusJadwalInput};
use crate::repositories::{AuditRepository, KaryawanRepository, PesangonRepository};
use crate::services::{audit, pesangon as svc, thr, validasi};
use crate::AppState;
use axum::{extract::{Path, State}, Json};
use chrono::{Local, NaiveDate};
use serde::Deserialize;

fn sekarang() -> String { Local::now().format("%Y-%m-%dT%H:%M:%S").to_string() }

fn wajib_hr_manajer(user: &AuthUser) -> AppResult<()> {
    if user.peran != "Admin HR" && user.peran != "Manajer" {
        return Err(AppError::Forbidden("hanya Admin HR atau Manajer yang boleh mengelola pesangon".into()));
    }
    Ok(())
}

pub async fn referensi(State(st): State<AppState>, _u: AuthUser) -> AppResult<Json<ReferensiPesangonResponse>> {
    let repo = PesangonRepository::new(st.db.clone());
    Ok(Json(ReferensiPesangonResponse {
        band_pesangon: repo.list_band_pesangon().await?,
        band_upmk: repo.list_band_upmk().await?,
        alasan: repo.list_alasan().await?,
    }))
}

/// Hitung rincian dari input (dipakai pratinjau & simpan).
async fn hitung(st: &AppState, body: &PesangonHitungInput) -> AppResult<PesangonHitungResponse> {
    validasi::validasi_pesangon_hitung(body)?;
    let k = KaryawanRepository::new(st.db.clone()).find_by_id(body.karyawan_id).await?
        .ok_or_else(|| AppError::not_found("karyawan tidak ditemukan"))?;
    let repo = PesangonRepository::new(st.db.clone());
    let alasan = repo.find_alasan_kode(&body.alasan_kode).await?
        .ok_or_else(|| AppError::bad("alasan_kode tidak dikenal; lihat referensi alasan PHK"))?;
    let masuk = NaiveDate::parse_from_str(&k.tanggal_masuk, "%Y-%m-%d")
        .map_err(|_| AppError::bad("tanggal_masuk karyawan tidak valid"))?;
    let phk = NaiveDate::parse_from_str(&body.tanggal_phk, "%Y-%m-%d")
        .map_err(|_| AppError::bad("tanggal_phk tidak valid"))?;
    if phk < masuk {
        return Err(AppError::bad("tanggal_phk tidak boleh sebelum tanggal_masuk"));
    }
    let masa = thr::masa_kerja_bulan(masuk, phk);
    let upah = thr::upah_sebulan(&st.db, k.id, k.gaji_pokok).await?;
    let h = svc::hitung_pesangon(&st.db, masa, upah, alasan.pengali_pesangon, alasan.pengali_upmk, body.penggantian_hak.unwrap_or(0)).await?;
    Ok(PesangonHitungResponse {
        karyawan_id: k.id, karyawan_nama: k.nama.clone(), tanggal_phk: body.tanggal_phk.clone(),
        alasan_kode: alasan.kode.clone(), alasan_nama: alasan.nama.clone(),
        pengali_pesangon: h.pengali_pesangon, pengali_upmk: h.pengali_upmk,
        masa_kerja_bulan: h.masa_kerja_bulan, upah_sebulan: h.upah_sebulan,
        bulan_pesangon: h.bulan_pesangon, nominal_pesangon: h.nominal_pesangon,
        bulan_upmk: h.bulan_upmk, nominal_upmk: h.nominal_upmk,
        penggantian_hak: h.penggantian_hak, total: h.total,
    })
}

pub async fn hitung_preview(State(st): State<AppState>, user: AuthUser, ValidJson(body): ValidJson<PesangonHitungInput>) -> AppResult<Json<PesangonHitungResponse>> {
    wajib_hr_manajer(&user)?;
    Ok(Json(hitung(&st, &body).await?))
}

#[derive(Deserialize)]
pub struct ListQuery { pub karyawan_id: Option<i32> }

pub async fn list(State(st): State<AppState>, _u: AuthUser, ValidQuery(q): ValidQuery<ListQuery>) -> AppResult<Json<Vec<PesangonResponse>>> {
    Ok(Json(PesangonRepository::new(st.db.clone()).list(q.karyawan_id).await?))
}

pub async fn create(State(st): State<AppState>, user: AuthUser, ValidJson(body): ValidJson<PesangonHitungInput>) -> AppResult<Json<PesangonResponse>> {
    wajib_hr_manajer(&user)?;
    let r = hitung(&st, &body).await?;
    let repo = PesangonRepository::new(st.db.clone());
    let h = svc::hitung_pesangon(&st.db, r.masa_kerja_bulan, r.upah_sebulan, r.pengali_pesangon, r.pengali_upmk, r.penggantian_hak).await?;
    let dibuat = repo.create(&h, r.karyawan_id, &r.karyawan_nama, &r.tanggal_phk, &r.alasan_kode, &r.alasan_nama, body.keterangan.as_deref(), &sekarang()).await?;
    audit::catat(&AuditRepository::new(st.db.clone()), Some(&user), "BUAT", "pesangon", Some(dibuat.id),
        format!("Catatan pesangon {} ({}): total Rp{}", dibuat.karyawan_nama, dibuat.alasan_nama, dibuat.total)).await;
    Ok(Json(dibuat))
}

pub async fn update_status(State(st): State<AppState>, user: AuthUser, Path(raw): Path<String>, ValidJson(body): ValidJson<StatusJadwalInput>) -> AppResult<Json<PesangonResponse>> {
    wajib_hr_manajer(&user)?;
    let id = validasi::parse_id(&raw, "id pesangon")?;
    validasi::validasi_status_terbayar(&body.status, "status")?;
    let diubah = PesangonRepository::new(st.db.clone()).set_status(id, &body.status, &sekarang()).await?
        .ok_or_else(|| AppError::not_found("catatan pesangon tidak ditemukan"))?;
    audit::catat(&AuditRepository::new(st.db.clone()), Some(&user), "STATUS", "pesangon", Some(id),
        format!("Pesangon {} -> {}", diubah.karyawan_nama, body.status)).await;
    Ok(Json(diubah))
}

pub async fn hapus_tidak_didukung() -> axum::response::Response {
    use axum::response::IntoResponse;
    AppError::bad("catatan pesangon tidak dihapus; ubah statusnya").into_response()
}
