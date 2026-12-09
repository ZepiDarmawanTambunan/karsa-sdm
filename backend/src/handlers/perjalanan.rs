//! PERJALANAN DINAS (migrasi 006) — pengajuan, persetujuan, ekspor.
//!
//! Mengikuti pola cuti persis: validator Service dulu, relasi
//! karyawan tidak ditemukan -> 404, persetujuan hanya Admin HR /
//! Manajer (peran Karyawan -> 403). Bedanya dari cuti:
//! - total_biaya DIHITUNG server (service perjalanan), bukan input;
//! - TIDAK ada aturan lampiran yang memblokir persetujuan;
//! - persetujuan menyinkronkan absensi "Dinas" dan perubahan dari
//!   Disetujui ke status lain membersihkannya (service perjalanan);
//! - TIDAK ada DELETE: pengajuan yang salah diarahkan ke penolakan.
use crate::auth::AuthUser;
use crate::error::{AppError, AppResult, ValidJson, ValidQuery};
use crate::handlers::nama_karyawan;
use crate::models::{PengajuanStatusInput, PerjalananInput, PerjalananResponse};
use crate::repositories::{KaryawanRepository, PerjalananRepository};
use crate::services::{perjalanan as svc, persetujuan, validasi};
use crate::AppState;
use axum::{extract::{Path, State}, http::{header, StatusCode}, response::IntoResponse, Json};
use serde::Deserialize;

#[derive(Deserialize)]
pub struct ListQuery {
    pub status: Option<String>,
    pub dari: Option<String>,
    pub sampai: Option<String>,
    pub karyawan_id: Option<i32>,
}

fn resp(p: crate::entities::perjalanan_dinas::Model) -> PerjalananResponse {
    // Nama/divisi/jabatan dari SNAPSHOT baris perjalanan (migrasi
    // 006); fallback master hanya untuk baris tanpa snapshot
    // (diisi resp_lengkap).
    let nama = p.nama_snapshot.clone().filter(|n| !n.is_empty()).unwrap_or_default();
    let divisi = p.divisi_snapshot.clone().unwrap_or_default();
    let jabatan = p.jabatan_snapshot.clone().unwrap_or_default();
    PerjalananResponse {
        karyawan_nama: nama, divisi, jabatan,
        jumlah_hari: svc::jumlah_hari(&p.tanggal_berangkat, &p.tanggal_kembali),
        id: p.id, karyawan_id: p.karyawan_id, tujuan: p.tujuan, keperluan: p.keperluan,
        tanggal_berangkat: p.tanggal_berangkat, tanggal_kembali: p.tanggal_kembali,
        biaya_transport: p.biaya_transport, biaya_penginapan: p.biaya_penginapan,
        uang_harian: p.uang_harian, total_biaya: p.total_biaya, status: p.status.clone(),
        status_label: persetujuan::label_status(&p.status),
        dibuat_pada: p.dibuat_pada,
    }
}

/// Seperti cuti: snapshot boleh kosong hanya pada baris sangat lama;
/// untuk itu nama diambil dari master karyawan (fallback).
async fn resp_lengkap(st: &AppState, p: crate::entities::perjalanan_dinas::Model) -> PerjalananResponse {
    let mut r = resp(p);
    if r.karyawan_nama.is_empty() {
        r.karyawan_nama = nama_karyawan(st, r.karyawan_id).await;
    }
    if r.divisi.is_empty() || r.jabatan.is_empty() {
        if let Ok(Some(k)) = KaryawanRepository::new(st.db.clone()).find_by_id(r.karyawan_id).await {
            if r.divisi.is_empty() { r.divisi = k.divisi.clone(); }
            if r.jabatan.is_empty() { r.jabatan = k.jabatan; }
        }
    }
    r
}

pub async fn list(State(st): State<AppState>, _u: AuthUser, ValidQuery(q): ValidQuery<ListQuery>) -> AppResult<Json<Vec<PerjalananResponse>>> {
    // Semua query divalidasi: status enum; dari/sampai tanggal
    // kalender sah dan rentangnya konsisten; karyawan_id positif
    // (non-numerik sudah ditolak ValidQuery dalam format tunggal).
    if let Some(s) = &q.status { if !s.is_empty() { validasi::validasi_status_perjalanan(s)?; } }
    let dari = match &q.dari { Some(d) if !d.is_empty() => Some(validasi::validasi_tanggal(d, "dari")?), _ => None };
    let sampai = match &q.sampai { Some(s) if !s.is_empty() => Some(validasi::validasi_tanggal(s, "sampai")?), _ => None };
    if let (Some(d), Some(s)) = (dari, sampai) {
        if s < d { return Err(AppError::bad("sampai tidak boleh lebih awal dari dari")); }
    }
    if let Some(kid) = q.karyawan_id { validasi::validasi_id(kid, "karyawan_id")?; }
    let repo = PerjalananRepository::new(st.db.clone());
    let mut out = Vec::new();
    for p in repo.list(q.status.as_deref(), q.dari.as_deref(), q.sampai.as_deref(), q.karyawan_id).await? {
        out.push(resp_lengkap(&st, p).await);
    }
    Ok(Json(out))
}

pub async fn get_one(State(st): State<AppState>, _u: AuthUser, Path(raw): Path<String>) -> AppResult<Json<PerjalananResponse>> {
    let id = validasi::parse_id(&raw, "id perjalanan")?;
    let p = PerjalananRepository::new(st.db.clone()).find_by_id(id).await?
        .ok_or_else(|| AppError::not_found("perjalanan dinas tidak ditemukan"))?;
    Ok(Json(resp_lengkap(&st, p).await))
}

pub async fn create(State(st): State<AppState>, _u: AuthUser, ValidJson(body): ValidJson<PerjalananInput>) -> AppResult<Json<PerjalananResponse>> {
    // Validator Service dulu, baru cek relasi karyawan (404).
    validasi::validasi_perjalanan(&body)?;
    validasi::validasi_id(body.karyawan_id, "karyawan_id")?;
    let k = KaryawanRepository::new(st.db.clone()).find_by_id(body.karyawan_id).await?
        .ok_or_else(|| AppError::not_found("karyawan tidak ditemukan"))?;
    // Sama seperti cuti: karyawan Nonaktif tidak dapat pengajuan baru.
    if k.status == "Nonaktif" {
        return Err(AppError::bad("karyawan berstatus Nonaktif tidak dapat diajukan perjalanan dinas baru; aktifkan kembali terlebih dahulu"));
    }
    let hari = svc::jumlah_hari(&body.tanggal_berangkat, &body.tanggal_kembali);
    let total = svc::hitung_total(body.biaya_transport, body.biaya_penginapan, body.uang_harian, hari);
    let dibuat_pada = chrono::Local::now().format("%Y-%m-%dT%H:%M:%S").to_string();
    let repo = PerjalananRepository::new(st.db.clone());
    let p = repo.create(
        body.karyawan_id, &body.tujuan, &body.keperluan, &body.tanggal_berangkat, &body.tanggal_kembali,
        body.biaya_transport, body.biaya_penginapan, body.uang_harian, total,
        &k.nama, &k.divisi, &k.jabatan, &dibuat_pada,
        persetujuan::status_awal(k.atasan_id),
    ).await?;
    Ok(Json(resp_lengkap(&st, p).await))
}

/// Ubah status perjalanan mengikuti alur BERJENJANG (migrasi 012)
/// — hak proses per tingkat sama seperti cuti. Efek absensi hanya
/// pada PERSETUJUAN FINAL: menjadi Disetujui -> baris "Dinas"
/// dibuat untuk tanggal yang kosong; berubah dari Disetujui ke
/// status lain -> baris "Dinas" otomatis pengajuan ini dibersihkan
/// (status akhir tidak dapat diubah lagi, jadi arah kedua hanya
/// relevan untuk baris lama pra-berjenjang).
pub async fn update_status(State(st): State<AppState>, user: AuthUser, Path(raw): Path<String>, ValidJson(body): ValidJson<PengajuanStatusInput>) -> AppResult<Json<PerjalananResponse>> {
    let id = validasi::parse_id(&raw, "id perjalanan")?;
    validasi::validasi_aksi_pengajuan(&body.status)?;
    let repo = PerjalananRepository::new(st.db.clone());
    let sebelum = repo.find_by_id(id).await?
        .ok_or_else(|| AppError::not_found("perjalanan dinas tidak ditemukan"))?;
    if !persetujuan::sedang_menunggu(&sebelum.status) {
        return Err(AppError::bad("pengajuan perjalanan ini sudah berstatus akhir dan tidak dapat diproses lagi"));
    }
    let k = KaryawanRepository::new(st.db.clone()).find_by_id(sebelum.karyawan_id).await?;
    let atasan_id = k.as_ref().and_then(|k| k.atasan_id);
    if body.status == "Dibatalkan" {
        if !persetujuan::boleh_batalkan(&user, sebelum.karyawan_id) {
            return Err(AppError::Forbidden("hanya pemilik pengajuan atau Admin HR/Manajer yang boleh membatalkan perjalanan dinas".into()));
        }
    } else if !persetujuan::boleh_proses(&user, &sebelum.status, atasan_id) {
        return Err(AppError::Forbidden("anda tidak berhak memproses perjalanan dinas pada tingkat persetujuan ini".into()));
    }
    let target = persetujuan::status_berikut(&sebelum.status, &body.status)
        .ok_or_else(|| AppError::bad("transisi status tidak sah"))?;
    let p = repo.update_status(id, target).await?
        .ok_or_else(|| AppError::not_found("perjalanan dinas tidak ditemukan"))?;
    if target == persetujuan::DISETUJUI {
        svc::sinkronkan_absensi_dinas(&st.db, &p).await?;
    }
    crate::services::audit::catat(&crate::repositories::AuditRepository::new(st.db.clone()), Some(&user),
        "KEPUTUSAN", "perjalanan", Some(p.id),
        format!("Perjalanan dinas #{} {} -> {} oleh {}", p.id, sebelum.status, p.status, user.nama)).await;
    Ok(Json(resp_lengkap(&st, p).await))
}

/// DELETE perjalanan dinas secara eksplisit menjawab 405 dalam
/// format error tunggal: pengajuan TIDAK dihapus — yang salah
/// diarahkan ke status Ditolak agar riwayatnya tetap ada.
pub async fn hapus_tidak_didukung() -> axum::response::Response {
    use axum::response::IntoResponse;
    AppError::respons(StatusCode::METHOD_NOT_ALLOWED, "METHOD_NOT_ALLOWED",
        "Perjalanan dinas tidak dapat dihapus. Gunakan perubahan status menjadi Ditolak.")
        .into_response()
}

fn csv_escape(s: &str) -> String {
    if s.contains(',') || s.contains('"') || s.contains('\n') { format!("\"{}\"", s.replace('"', "\"\"")) } else { s.to_string() }
}

/// Export CSV — rute ini didaftarkan SEBELUM /perjalanan/:id agar tidak bentrok.
pub async fn export(State(st): State<AppState>, _u: AuthUser) -> AppResult<impl IntoResponse> {
    let repo = PerjalananRepository::new(st.db.clone());
    let mut csv = String::from("id,karyawan_id,karyawan_nama,divisi,jabatan,tujuan,keperluan,tanggal_berangkat,tanggal_kembali,jumlah_hari,biaya_transport,biaya_penginapan,uang_harian,total_biaya,status\n");
    for p in repo.list(None, None, None, None).await? {
        let r = resp_lengkap(&st, p).await;
        csv.push_str(&format!("{},{},{},{},{},{},{},{},{},{},{},{},{},{},{}\n",
            r.id, r.karyawan_id, csv_escape(&r.karyawan_nama), csv_escape(&r.divisi), csv_escape(&r.jabatan),
            csv_escape(&r.tujuan), csv_escape(&r.keperluan), r.tanggal_berangkat, r.tanggal_kembali,
            r.jumlah_hari, r.biaya_transport, r.biaya_penginapan, r.uang_harian, r.total_biaya, r.status));
    }
    Ok((StatusCode::OK, [(header::CONTENT_TYPE, "text/csv; charset=utf-8")], csv))
}
