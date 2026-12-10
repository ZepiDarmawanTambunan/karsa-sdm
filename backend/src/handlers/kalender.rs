//! KALENDER LIBUR & SALDO CUTI (migrasi 010, Rancangan Bab 6).
//! Hari libur adalah DATA yang dikelola Admin HR/Manajer (tambah,
//! ubah, nonaktifkan — tidak dihapus). Master jenis cuti dibaca
//! semua pengguna login; saldo per karyawan dibuat lazy oleh
//! Service kalender dari kuota master.
use crate::auth::AuthUser;
use crate::error::{AppError, AppResult, ValidJson, ValidQuery};
use crate::models::{AktifInput, HariLiburInput, HariLiburResponse, JenisCutiResponse, LemburBerlakuInput, SaldoCutiResponse};
use crate::repositories::{KalenderRepository, KaryawanRepository};
use crate::services::{kalender as svc, validasi};
use crate::AppState;
use axum::{extract::{Path, State}, Json};
use serde::Deserialize;

#[derive(Deserialize)]
pub struct LiburQuery { pub tahun: Option<i32> }
#[derive(Deserialize)]
pub struct SaldoQuery { pub tahun: Option<i32> }

fn hanya_hr_manajer(user: &AuthUser) -> AppResult<()> {
    if user.peran != "Admin HR" && user.peran != "Manajer" {
        return Err(AppError::Forbidden("hanya Admin HR atau Manajer yang boleh mengelola hari libur".into()));
    }
    Ok(())
}

pub async fn list_libur(State(st): State<AppState>, _u: AuthUser, ValidQuery(q): ValidQuery<LiburQuery>) -> AppResult<Json<Vec<HariLiburResponse>>> {
    if let Some(t) = q.tahun {
        if !(1950..=2100).contains(&t) { return Err(AppError::bad("tahun di luar rentang yang masuk akal (1950–2100)")); }
    }
    let repo = KalenderRepository::new(st.db.clone());
    Ok(Json(repo.list_libur(q.tahun, false).await?))
}

pub async fn create_libur(State(st): State<AppState>, user: AuthUser, ValidJson(body): ValidJson<HariLiburInput>) -> AppResult<Json<HariLiburResponse>> {
    hanya_hr_manajer(&user)?;
    validasi::validasi_hari_libur(&body)?;
    let repo = KalenderRepository::new(st.db.clone());
    if repo.find_libur_tanggal(&body.tanggal).await?.is_some() {
        return Err(AppError::conflict("tanggal itu sudah terdaftar sebagai hari libur aktif; ubah atau nonaktifkan yang lama terlebih dahulu"));
    }
    Ok(Json(repo.create_libur_flag(&body.tanggal, &body.nama, &body.jenis, body.sumber.as_deref(), body.lembur_berlaku.unwrap_or(true)).await?))
}

pub async fn update_libur(State(st): State<AppState>, user: AuthUser, Path(raw): Path<String>, ValidJson(body): ValidJson<HariLiburInput>) -> AppResult<Json<HariLiburResponse>> {
    hanya_hr_manajer(&user)?;
    let id = validasi::parse_id(&raw, "id hari libur")?;
    validasi::validasi_hari_libur(&body)?;
    let repo = KalenderRepository::new(st.db.clone());
    if let Some(lain) = repo.find_libur_tanggal(&body.tanggal).await? {
        if lain.id != id {
            return Err(AppError::conflict("tanggal itu sudah terdaftar sebagai hari libur aktif lain"));
        }
    }
    let mut hasil = repo.update_libur(id, &body.tanggal, &body.nama, &body.jenis, body.sumber.as_deref()).await?
        .ok_or_else(|| AppError::not_found("hari libur tidak ditemukan"))?;
    // Flag lembur (migrasi 024): hanya diubah bila klien mengirimnya.
    if let Some(berlaku) = body.lembur_berlaku {
        hasil = repo.set_libur_lembur_berlaku(id, berlaku).await?
            .ok_or_else(|| AppError::not_found("hari libur tidak ditemukan"))?;
    }
    Ok(Json(hasil))
}

/// PUT /kalender/libur/:id/lembur-berlaku — toggle perusahaan:
/// hari libur ini hari lembur yang berlaku atau bukan (migrasi
/// 024). Bila bukan, pengajuan lembur pada tanggal itu ditolak.
pub async fn set_lembur_berlaku(State(st): State<AppState>, user: AuthUser, Path(raw): Path<String>, ValidJson(body): ValidJson<LemburBerlakuInput>) -> AppResult<Json<HariLiburResponse>> {
    hanya_hr_manajer(&user)?;
    let id = validasi::parse_id(&raw, "id hari libur")?;
    let repo = KalenderRepository::new(st.db.clone());
    repo.set_libur_lembur_berlaku(id, body.lembur_berlaku).await?
        .map(Json).ok_or_else(|| AppError::not_found("hari libur tidak ditemukan"))
}

pub async fn status_libur(State(st): State<AppState>, user: AuthUser, Path(raw): Path<String>, ValidJson(body): ValidJson<AktifInput>) -> AppResult<Json<HariLiburResponse>> {
    hanya_hr_manajer(&user)?;
    let id = validasi::parse_id(&raw, "id hari libur")?;
    let repo = KalenderRepository::new(st.db.clone());
    repo.set_libur_aktif(id, body.aktif).await?
        .map(Json).ok_or_else(|| AppError::not_found("hari libur tidak ditemukan"))
}

/// DELETE hari libur secara eksplisit 405: hari libur dinonaktifkan
/// agar penentuan lembur/cuti masa lalu tetap dapat diaudit.
pub async fn hapus_libur_tidak_didukung() -> axum::response::Response {
    use axum::response::IntoResponse;
    AppError::respons(axum::http::StatusCode::METHOD_NOT_ALLOWED, "METHOD_NOT_ALLOWED",
        "Hari libur tidak dapat dihapus. Nonaktifkan lewat perubahan status aktif.")
        .into_response()
}

/// Master jenis cuti (semua yang aktif + nonaktif untuk referensi).
pub async fn list_jenis(State(st): State<AppState>, _u: AuthUser) -> AppResult<Json<Vec<JenisCutiResponse>>> {
    let repo = KalenderRepository::new(st.db.clone());
    Ok(Json(repo.list_jenis(false).await?))
}

/// Saldo cuti satu karyawan pada satu tahun: baris dibuat lazy dari
/// master untuk semua jenis berkuota; jenis tanpa kuota tidak
/// tampil (tidak ada saldo yang perlu dilacak).
pub async fn list_saldo(State(st): State<AppState>, _u: AuthUser, Path(raw): Path<String>, ValidQuery(q): ValidQuery<SaldoQuery>) -> AppResult<Json<Vec<SaldoCutiResponse>>> {
    let kid = validasi::parse_id(&raw, "id karyawan")?;
    KaryawanRepository::new(st.db.clone()).find_by_id(kid).await?
        .ok_or_else(|| AppError::not_found("karyawan tidak ditemukan"))?;
    let tahun = q.tahun.unwrap_or_else(|| {
        use chrono::Datelike;
        chrono::Local::now().year()
    });
    if !(1950..=2100).contains(&tahun) { return Err(AppError::bad("tahun di luar rentang yang masuk akal (1950–2100)")); }
    let repo = KalenderRepository::new(st.db.clone());
    // Pastikan baris saldo tahun itu ada untuk semua jenis berkuota.
    for jenis in repo.list_jenis(true).await? {
        if jenis.kuota_hari.is_some() {
            let _ = svc::saldo_atau_buat(&st.db, kid, &jenis, tahun).await?;
        }
    }
    let mut out = Vec::new();
    for s in repo.list_saldo_karyawan(kid, tahun).await? {
        let jenis = repo.find_jenis_by_id(s.jenis_cuti_id).await?;
        out.push(SaldoCutiResponse {
            id: s.id, karyawan_id: s.karyawan_id, jenis_cuti_id: s.jenis_cuti_id,
            jenis_kode: jenis.as_ref().map(|j| j.kode.clone()).unwrap_or_default(),
            jenis_nama: jenis.as_ref().map(|j| j.nama.clone()).unwrap_or_default(),
            tahun: s.tahun, kuota_awal: s.kuota_awal, dibawa: s.dibawa,
            terpakai: s.terpakai, sisa: s.kuota_awal + s.dibawa - s.terpakai,
        });
    }
    Ok(Json(out))
}
