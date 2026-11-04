use crate::auth::AuthUser;
use crate::error::{AppError, AppResult, ValidJson, ValidQuery};
use crate::services::validasi;
use crate::handlers::nama_karyawan;
use crate::models::{CutiInput, CutiResponse, StatusInput};
use crate::repositories::{CutiRepository, KaryawanRepository};
use crate::AppState;
use axum::{extract::{Path, State}, http::{header, StatusCode}, response::IntoResponse, Json};
use serde::Deserialize;

#[derive(Deserialize)]
pub struct ListQuery { pub status: Option<String> }

async fn resp(st: &AppState, c: crate::entities::cuti::Model) -> CutiResponse {
    // Nama/divisi dari SNAPSHOT baris cuti (migrasi 002); fallback master
    // hanya untuk baris sangat lama tanpa snapshot.
    let nama = match &c.nama_snapshot { Some(n) if !n.is_empty() => n.clone(), _ => nama_karyawan(st, c.karyawan_id).await };
    let divisi = match &c.divisi_snapshot { Some(d) if !d.is_empty() => d.clone(), _ => KaryawanRepository::new(st.db.clone()).find_by_id(c.karyawan_id).await.ok().flatten().map(|k| k.divisi).unwrap_or_default() };
    CutiResponse {
        karyawan_nama: nama, divisi,
        id: c.id, karyawan_id: c.karyawan_id, jenis: c.jenis, tanggal_mulai: c.tanggal_mulai,
        tanggal_selesai: c.tanggal_selesai, alasan: c.alasan, status: c.status,
    }
}

pub async fn list(State(st): State<AppState>, _u: AuthUser, ValidQuery(q): ValidQuery<ListQuery>) -> AppResult<Json<Vec<CutiResponse>>> {
    if let Some(s) = &q.status { if !s.is_empty() { validasi::validasi_status_cuti(s)?; } }
    let repo = CutiRepository::new(st.db.clone());
    let mut out = Vec::new();
    for c in repo.list(q.status.as_deref()).await? { out.push(resp(&st, c).await); }
    Ok(Json(out))
}

pub async fn create(State(st): State<AppState>, _u: AuthUser, ValidJson(body): ValidJson<CutiInput>) -> AppResult<Json<CutiResponse>> {
    // Validator Service dulu (termasuk konsistensi rentang tanggal),
    // baru cek relasi karyawan (tidak ditemukan -> 404 NOT_FOUND).
    validasi::validasi_cuti(&body)?;
    validasi::validasi_id(body.karyawan_id, "karyawan_id")?;
    let k = KaryawanRepository::new(st.db.clone()).find_by_id(body.karyawan_id).await?
        .ok_or_else(|| AppError::not_found("karyawan tidak ditemukan"))?;
    // Karyawan Nonaktif tidak dapat mengajukan cuti baru (riwayat cuti
    // lamanya tetap tersimpan dan tampil).
    if k.status == "Nonaktif" {
        return Err(AppError::bad("karyawan berstatus Nonaktif tidak dapat mengajukan cuti baru; aktifkan kembali terlebih dahulu"));
    }
    let repo = CutiRepository::new(st.db.clone());
    let c = repo.create(body.karyawan_id, &body.jenis, &body.tanggal_mulai, &body.tanggal_selesai, body.alasan.as_deref().unwrap_or(""), &k.nama, &k.divisi).await?;
    Ok(Json(resp(&st, c).await))
}

/// Hanya Admin HR / Manajer yang boleh mengubah status cuti (403 untuk Karyawan).
pub async fn update_status(State(st): State<AppState>, user: AuthUser, Path(raw): Path<String>, ValidJson(body): ValidJson<StatusInput>) -> AppResult<Json<CutiResponse>> {
    let id = validasi::parse_id(&raw, "id cuti")?;
    if user.peran != "Admin HR" && user.peran != "Manajer" {
        return Err(AppError::Forbidden("hanya Admin HR atau Manajer yang boleh mengubah status cuti".into()));
    }
    validasi::validasi_status_cuti(&body.status)?;
    let repo = CutiRepository::new(st.db.clone());
    if body.status == "Disetujui" {
        // Aturan lampiran cuti sakit: jenis sakit — nilai di UI adalah
        // "Sakit" (seed lama memakai "Izin Sakit", keduanya dikenali)
        // dengan durasi inklusif > 1 hari WAJIB punya lampiran aktif
        // (Surat Dokter / Bukti Lainnya) sebelum boleh disetujui.
        let existing = repo.find_by_id(id).await?
            .ok_or_else(|| AppError::not_found("cuti tidak ditemukan"))?;
        if existing.jenis.to_lowercase().contains("sakit") {
            let mulai = validasi::validasi_tanggal(&existing.tanggal_mulai, "tanggal_mulai")?;
            let selesai = validasi::validasi_tanggal(&existing.tanggal_selesai, "tanggal_selesai")?;
            let durasi = (selesai - mulai).num_days() + 1;
            if durasi > 1 {
                let jumlah = crate::repositories::DokumenRepository::new(st.db.clone())
                    .hitung_lampiran_cuti(id).await?;
                if jumlah == 0 {
                    return Err(AppError::bad("Cuti sakit lebih dari 1 hari wajib melampirkan Surat Dokter/Bukti Lainnya sebelum disetujui"));
                }
            }
        }
    }
    let c = repo.update_status(id, &body.status).await?.ok_or_else(|| AppError::not_found("cuti tidak ditemukan"))?;
    Ok(Json(resp(&st, c).await))
}

fn csv_escape(s: &str) -> String {
    if s.contains(',') || s.contains('"') || s.contains('\n') { format!("\"{}\"", s.replace('"', "\"\"")) } else { s.to_string() }
}

/// Export CSV — rute ini didaftarkan SEBELUM /cuti/:id agar tidak bentrok.
pub async fn export(State(st): State<AppState>, _u: AuthUser) -> AppResult<impl IntoResponse> {
    let repo = CutiRepository::new(st.db.clone());
    let mut csv = String::from("id,karyawan_id,karyawan_nama,jenis,tanggal_mulai,tanggal_selesai,alasan,status\n");
    for c in repo.list(None).await? {
        let nama = nama_karyawan(&st, c.karyawan_id).await;
        csv.push_str(&format!("{},{},{},{},{},{},{},{}\n",
            c.id, c.karyawan_id, csv_escape(&nama), csv_escape(&c.jenis), c.tanggal_mulai, c.tanggal_selesai, csv_escape(&c.alasan), c.status));
    }
    Ok((StatusCode::OK, [(header::CONTENT_TYPE, "text/csv; charset=utf-8")], csv))
}
