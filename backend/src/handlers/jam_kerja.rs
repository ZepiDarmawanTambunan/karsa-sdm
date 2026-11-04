//! JAM KERJA (fixed + shift) & ROSTER — migrasi 004.
//!
//! Pola jam kerja bertipe TETAP (fixed working hours: bawaan
//! perusahaan + hari kerja) dan SHIFT (shift working hours: dipasang
//! ke karyawan lewat roster per tanggal, boleh lintas tengah malam).
//! Menulis pola & roster hanya boleh Admin HR / Manajer (Karyawan
//! 403); membaca boleh semua peran yang login.
//!
//! Pola yang sudah berelasi (punya roster / sudah menjadi snapshot
//! riwayat absensi) TIDAK dihapus — dinonaktifkan. Roster adalah
//! jadwal ke depan (bukan riwayat) sehingga boleh dihapus/diubah:
//! memasang ulang pasangan (karyawan, tanggal) yang sama mengganti
//! shift-nya (upsert, terdokumentasi di Repository).
use crate::auth::AuthUser;
use crate::error::{AppError, AppResult, ValidJson, ValidQuery};
use crate::models::{AktifInput, JamKerjaInput, JamKerjaResponse, RosterInput, RosterResponse};
use crate::repositories::{JamKerjaRepository, KaryawanRepository, RosterRepository};
use crate::services::validasi;
use crate::AppState;
use axum::{extract::{Path, State}, Json};
use serde::Deserialize;
use serde_json::{json, Value};

fn wajib_pengelola(user: &AuthUser) -> AppResult<()> {
    if user.peran != "Admin HR" && user.peran != "Manajer" {
        return Err(AppError::Forbidden("hanya Admin HR atau Manajer yang boleh mengatur jam kerja & roster".into()));
    }
    Ok(())
}

pub async fn list_pola(State(st): State<AppState>, _u: AuthUser) -> AppResult<Json<Vec<JamKerjaResponse>>> {
    let repo = JamKerjaRepository::new(st.db.clone());
    Ok(Json(repo.list().await?))
}

pub async fn create_pola(State(st): State<AppState>, user: AuthUser, ValidJson(body): ValidJson<JamKerjaInput>) -> AppResult<Json<JamKerjaResponse>> {
    wajib_pengelola(&user)?;
    validasi::validasi_jam_kerja(&body)?;
    let repo = JamKerjaRepository::new(st.db.clone());
    if repo.find_by_nama(&body.nama).await?.is_some() {
        return Err(AppError::conflict("nama pola jam kerja sudah dipakai; gunakan nama yang berbeda"));
    }
    Ok(Json(repo.create(&body).await?))
}

pub async fn update_pola(State(st): State<AppState>, user: AuthUser, Path(raw): Path<String>, ValidJson(body): ValidJson<JamKerjaInput>) -> AppResult<Json<JamKerjaResponse>> {
    let id = validasi::parse_id(&raw, "id pola jam kerja")?;
    wajib_pengelola(&user)?;
    validasi::validasi_jam_kerja(&body)?;
    let repo = JamKerjaRepository::new(st.db.clone());
    if let Some(lain) = repo.find_by_nama(&body.nama).await? {
        if lain.id != id {
            return Err(AppError::conflict("nama pola jam kerja sudah dipakai pola lain; gunakan nama yang berbeda"));
        }
    }
    repo.update(id, &body).await?.map(Json).ok_or_else(|| AppError::not_found("pola jam kerja tidak ditemukan"))
}

/// Nonaktifkan/aktifkan pola (PUT /jam-kerja/:id/status). Pola
/// nonaktif tidak bisa dipasang ke roster BARU; roster lama yang
/// sudah terpasang tetap dihormati saat check-in.
pub async fn update_status_pola(State(st): State<AppState>, user: AuthUser, Path(raw): Path<String>, ValidJson(body): ValidJson<AktifInput>) -> AppResult<Json<JamKerjaResponse>> {
    let id = validasi::parse_id(&raw, "id pola jam kerja")?;
    wajib_pengelola(&user)?;
    let repo = JamKerjaRepository::new(st.db.clone());
    repo.update_aktif(id, body.aktif).await?.map(Json).ok_or_else(|| AppError::not_found("pola jam kerja tidak ditemukan"))
}

#[derive(Deserialize)]
pub struct RosterQuery { pub dari: Option<String>, pub sampai: Option<String>, pub karyawan_id: Option<i32> }

async fn roster_resp(st: &AppState, r: crate::entities::roster::Model) -> RosterResponse {
    let karyawan_nama = KaryawanRepository::new(st.db.clone()).find_by_id(r.karyawan_id).await.ok().flatten().map(|k| k.nama).unwrap_or_default();
    let jam_kerja_nama = JamKerjaRepository::new(st.db.clone()).find_by_id(r.jam_kerja_id).await.ok().flatten().map(|j| j.nama).unwrap_or_default();
    RosterResponse { id: r.id, karyawan_id: r.karyawan_id, karyawan_nama, tanggal: r.tanggal, jam_kerja_id: r.jam_kerja_id, jam_kerja_nama }
}

pub async fn list_roster(State(st): State<AppState>, _u: AuthUser, ValidQuery(q): ValidQuery<RosterQuery>) -> AppResult<Json<Vec<RosterResponse>>> {
    // Query tervalidasi: dari/sampai tanggal kalender sah, dari ≤ sampai.
    let dari = match &q.dari { Some(d) if !d.is_empty() => Some(validasi::validasi_tanggal(d, "dari")?), _ => None };
    let sampai = match &q.sampai { Some(s) if !s.is_empty() => Some(validasi::validasi_tanggal(s, "sampai")?), _ => None };
    if let (Some(d), Some(s)) = (dari, sampai) {
        if d > s { return Err(AppError::bad("tanggal 'dari' tidak boleh lebih akhir dari 'sampai'")); }
    }
    if let Some(kid) = q.karyawan_id { validasi::validasi_id(kid, "karyawan_id")?; }
    let repo = RosterRepository::new(st.db.clone());
    let rows = repo.list(q.dari.as_deref(), q.sampai.as_deref(), q.karyawan_id).await?;
    let mut out = Vec::new();
    for r in rows { out.push(roster_resp(&st, r).await); }
    Ok(Json(out))
}

/// Pasang roster (POST /roster). Pasangan (karyawan, tanggal) yang
/// sudah ada akan DIGANTI shift-nya (upsert). Pola yang dirujuk
/// harus ada (404), bertipe SHIFT (400), dan masih aktif (400).
pub async fn create_roster(State(st): State<AppState>, user: AuthUser, ValidJson(body): ValidJson<RosterInput>) -> AppResult<Json<RosterResponse>> {
    wajib_pengelola(&user)?;
    validasi::validasi_roster(&body)?;
    validasi::validasi_id(body.karyawan_id, "karyawan_id")?;
    validasi::validasi_id(body.jam_kerja_id, "jam_kerja_id")?;
    let kary = KaryawanRepository::new(st.db.clone());
    kary.find_by_id(body.karyawan_id).await?
        .ok_or_else(|| AppError::not_found("karyawan untuk roster tidak ditemukan"))?;
    let pola_repo = JamKerjaRepository::new(st.db.clone());
    let pola = pola_repo.find_by_id(body.jam_kerja_id).await?
        .ok_or_else(|| AppError::not_found("pola jam kerja untuk roster tidak ditemukan"))?;
    if pola.tipe != "SHIFT" {
        return Err(AppError::bad("roster hanya dapat memakai pola bertipe SHIFT; pola TETAP berlaku otomatis tanpa roster"));
    }
    if !pola.aktif {
        return Err(AppError::bad("pola shift tersebut Nonaktif; aktifkan kembali atau pilih shift lain"));
    }
    let repo = RosterRepository::new(st.db.clone());
    let dibuat = repo.upsert(body.karyawan_id, &body.tanggal, body.jam_kerja_id).await?;
    Ok(Json(roster_resp(&st, dibuat).await))
}

/// Hapus roster (DELETE /roster/:id) — jadwal ke depan, bukan
/// riwayat, jadi boleh dihapus. Riwayat absensi yang sudah telanjur
/// tercatat dari roster ini tidak berubah (punya snapshot sendiri).
pub async fn delete_roster(State(st): State<AppState>, user: AuthUser, Path(raw): Path<String>) -> AppResult<Json<Value>> {
    let id = validasi::parse_id(&raw, "id roster")?;
    wajib_pengelola(&user)?;
    let repo = RosterRepository::new(st.db.clone());
    if repo.delete(id).await? {
        Ok(Json(json!({ "ok": true, "pesan": "roster terhapus" })))
    } else {
        Err(AppError::not_found("roster tidak ditemukan"))
    }
}
