//! KLAIM & KASBON (migrasi 016).
//!
//! Klaim: pengajuan reimbursement dengan persetujuan berjenjang
//! generik yang sama seperti cuti/lembur (MENUNGGU_ATASAN ->
//! MENUNGGU_HR -> Disetujui). Klaim Disetujui masuk payroll
//! periode bulan tanggalnya sebagai penghasilan NON-kena-pajak
//! (lihat services::payroll). Lampiran lewat sistem dokumen
//! (pemilik KLAIM, kategori "Bukti Klaim").
//!
//! Kasbon: pinjaman karyawan yang dipotong otomatis dari payroll
//! sebesar min(cicilan, sisa); sisa dihitung dari pembayaran
//! tercatat. CRUD Admin HR & Manajer; kasbon tidak dihapus —
//! dibatalkan (hanya sebelum ada pembayaran) atau lunas otomatis.
use crate::auth::AuthUser;
use crate::error::{AppError, AppResult, ValidJson, ValidQuery};
use crate::models::{KategoriKlaimInput, KategoriKlaimResponse, KasbonInput, KasbonResponse, KasbonUpdateInput, KlaimInput, KlaimResponse, PengajuanStatusInput};
use crate::repositories::{AuditRepository, KaryawanRepository, KlaimRepository};
use crate::services::{audit, klaim as svc, persetujuan, validasi};
use crate::AppState;
use axum::{extract::{Path, State}, Json};
use chrono::Local;
use serde::Deserialize;

fn sekarang() -> String { Local::now().format("%Y-%m-%dT%H:%M:%S").to_string() }

fn wajib_hr_manajer(user: &AuthUser) -> AppResult<()> {
    if user.peran != "Admin HR" && user.peran != "Manajer" {
        return Err(AppError::Forbidden("hanya Admin HR atau Manajer yang boleh melakukan aksi ini".into()));
    }
    Ok(())
}

// ---------- Kategori klaim ----------

pub async fn list_kategori(State(st): State<AppState>, _u: AuthUser) -> AppResult<Json<Vec<KategoriKlaimResponse>>> {
    let repo = KlaimRepository::new(st.db.clone());
    Ok(Json(repo.list_kategori(false).await?))
}

pub async fn create_kategori(State(st): State<AppState>, user: AuthUser, ValidJson(body): ValidJson<KategoriKlaimInput>) -> AppResult<Json<KategoriKlaimResponse>> {
    if user.peran != "Admin HR" {
        return Err(AppError::Forbidden("hanya Admin HR yang boleh menambah kategori klaim".into()));
    }
    validasi::validasi_kategori_klaim(&body.nama)?;
    let nama = body.nama.trim().to_string();
    let repo = KlaimRepository::new(st.db.clone());
    if repo.find_kategori_nama(&nama).await?.is_some() {
        return Err(AppError::conflict(format!("kategori klaim \"{nama}\" sudah ada")));
    }
    let dibuat = repo.create_kategori(&nama, &sekarang()).await?;
    audit::catat(&AuditRepository::new(st.db.clone()), Some(&user), "BUAT", "kategori_klaim", Some(dibuat.id),
        format!("Menambah kategori klaim {nama}")).await;
    Ok(Json(dibuat))
}

pub async fn status_kategori(State(st): State<AppState>, user: AuthUser, Path(raw): Path<String>, ValidJson(body): ValidJson<crate::models::AktifInput>) -> AppResult<Json<KategoriKlaimResponse>> {
    if user.peran != "Admin HR" {
        return Err(AppError::Forbidden("hanya Admin HR yang boleh mengubah kategori klaim".into()));
    }
    let id = validasi::parse_id(&raw, "id kategori klaim")?;
    let repo = KlaimRepository::new(st.db.clone());
    let diubah = repo.set_kategori_aktif(id, body.aktif).await?
        .ok_or_else(|| AppError::not_found("kategori klaim tidak ditemukan"))?;
    audit::catat(&AuditRepository::new(st.db.clone()), Some(&user), "STATUS", "kategori_klaim", Some(diubah.id),
        format!("Mengubah status kategori klaim {} menjadi {}", diubah.nama, if body.aktif { "aktif" } else { "nonaktif" })).await;
    Ok(Json(diubah))
}

// ---------- Klaim ----------

#[derive(Deserialize)]
pub struct ListQuery { pub karyawan_id: Option<i32>, pub status: Option<String> }

pub async fn list_klaim(State(st): State<AppState>, user: AuthUser, ValidQuery(q): ValidQuery<ListQuery>) -> AppResult<Json<Vec<KlaimResponse>>> {
    if let Some(s) = &q.status { if !s.is_empty() { validasi::validasi_status_klaim(s)?; } }
    if let Some(k) = q.karyawan_id { validasi::validasi_id(k, "karyawan_id")?; }
    // Self-service: peran Karyawan hanya melihat klaimnya sendiri.
    let filter = if user.peran == "Karyawan" { user.karyawan_id } else { q.karyawan_id };
    let repo = KlaimRepository::new(st.db.clone());
    let rows = repo.list_klaim(filter, q.status.as_deref()).await?;
    Ok(Json(rows.iter().map(svc::klaim_response).collect()))
}

pub async fn create_klaim(State(st): State<AppState>, user: AuthUser, ValidJson(body): ValidJson<KlaimInput>) -> AppResult<Json<KlaimResponse>> {
    validasi::validasi_klaim(&body)?;
    // Self-service: akun Karyawan hanya mengajukan untuk dirinya.
    if user.peran == "Karyawan" && user.karyawan_id != Some(body.karyawan_id) {
        return Err(AppError::Forbidden("akun Karyawan hanya dapat mengajukan klaim untuk dirinya sendiri".into()));
    }
    let krepo = KaryawanRepository::new(st.db.clone());
    let k = krepo.find_by_id(body.karyawan_id).await?
        .ok_or_else(|| AppError::not_found("karyawan tidak ditemukan"))?;
    if k.status != "Aktif" {
        return Err(AppError::bad("klaim hanya untuk karyawan berstatus Aktif"));
    }
    let repo = KlaimRepository::new(st.db.clone());
    let kategori = repo.find_kategori(body.kategori_id).await?
        .filter(|c| c.aktif)
        .ok_or_else(|| AppError::bad("kategori klaim tidak ditemukan atau sudah nonaktif"))?;
    let dibuat = repo.create_klaim(
        k.id, Some(kategori.id), &kategori.nama, &body.tanggal, body.nominal,
        body.keterangan.as_deref(), persetujuan::status_awal(k.atasan_id),
        &k.nama, &k.divisi, &sekarang(),
    ).await?;
    audit::catat(&AuditRepository::new(st.db.clone()), Some(&user), "BUAT", "klaim", Some(dibuat.id),
        format!("Klaim {} Rp{} untuk {} diajukan", kategori.nama, body.nominal, k.nama)).await;
    Ok(Json(svc::klaim_response(&dibuat)))
}

pub async fn update_status_klaim(State(st): State<AppState>, user: AuthUser, Path(raw): Path<String>, ValidJson(body): ValidJson<PengajuanStatusInput>) -> AppResult<Json<KlaimResponse>> {
    let id = validasi::parse_id(&raw, "id klaim")?;
    validasi::validasi_aksi_pengajuan(&body.status)?;
    let repo = KlaimRepository::new(st.db.clone());
    let existing = repo.find_klaim(id).await?
        .ok_or_else(|| AppError::not_found("klaim tidak ditemukan"))?;
    if !persetujuan::sedang_menunggu(&existing.status) {
        return Err(AppError::bad("klaim ini sudah berstatus akhir dan tidak dapat diproses lagi"));
    }
    if existing.masuk_payroll {
        return Err(AppError::bad("klaim sudah masuk payroll dan tidak dapat diubah lagi"));
    }
    let k = KaryawanRepository::new(st.db.clone()).find_by_id(existing.karyawan_id).await?;
    let atasan_id = k.as_ref().and_then(|k| k.atasan_id);
    if body.status == "Dibatalkan" {
        if !persetujuan::boleh_batalkan(&user, existing.karyawan_id) {
            return Err(AppError::Forbidden("hanya pemilik klaim atau Admin HR/Manajer yang boleh membatalkan klaim".into()));
        }
    } else if !persetujuan::boleh_proses(&user, &existing.status, atasan_id) {
        return Err(AppError::Forbidden("anda tidak berhak memproses klaim pada tingkat persetujuan ini".into()));
    }
    let target = persetujuan::status_berikut(&existing.status, &body.status)
        .ok_or_else(|| AppError::bad("transisi status tidak sah"))?;
    let diubah = repo.update_status_klaim(id, target, &sekarang()).await?
        .ok_or_else(|| AppError::not_found("klaim tidak ditemukan"))?;
    audit::catat(&AuditRepository::new(st.db.clone()), Some(&user), "KEPUTUSAN", "klaim", Some(diubah.id),
        format!("Klaim #{} ({}) {} -> {} oleh {}", diubah.id, diubah.kategori_snapshot, existing.status, diubah.status, user.nama)).await;
    Ok(Json(svc::klaim_response(&diubah)))
}

// ---------- Kasbon ----------

#[derive(Deserialize)]
pub struct KasbonListQuery { pub karyawan_id: Option<i32>, pub status: Option<String> }

pub async fn list_kasbon(State(st): State<AppState>, user: AuthUser, ValidQuery(q): ValidQuery<KasbonListQuery>) -> AppResult<Json<Vec<KasbonResponse>>> {
    if let Some(s) = &q.status { if !s.is_empty() { validasi::validasi_status_kasbon(s)?; } }
    if let Some(k) = q.karyawan_id { validasi::validasi_id(k, "karyawan_id")?; }
    // Self-service: peran Karyawan hanya melihat kasbonnya sendiri.
    let filter = if user.peran == "Karyawan" { user.karyawan_id } else { q.karyawan_id };
    let repo = KlaimRepository::new(st.db.clone());
    let mut out = Vec::new();
    for m in repo.list_kasbon(filter, q.status.as_deref()).await? {
        out.push(svc::kasbon_response(&repo, &m).await?);
    }
    Ok(Json(out))
}

pub async fn create_kasbon(State(st): State<AppState>, user: AuthUser, ValidJson(body): ValidJson<KasbonInput>) -> AppResult<Json<KasbonResponse>> {
    wajib_hr_manajer(&user)?;
    validasi::validasi_kasbon(&body)?;
    let krepo = KaryawanRepository::new(st.db.clone());
    let k = krepo.find_by_id(body.karyawan_id).await?
        .ok_or_else(|| AppError::not_found("karyawan tidak ditemukan"))?;
    if k.status != "Aktif" {
        return Err(AppError::bad("kasbon hanya untuk karyawan berstatus Aktif"));
    }
    let repo = KlaimRepository::new(st.db.clone());
    let dibuat = repo.create_kasbon(
        k.id, &body.tanggal, body.nominal, body.cicilan_per_bulan,
        body.keterangan.as_deref(), &k.nama, &k.divisi, &sekarang(),
    ).await?;
    audit::catat(&AuditRepository::new(st.db.clone()), Some(&user), "BUAT", "kasbon", Some(dibuat.id),
        format!("Kasbon Rp{} untuk {} (cicilan Rp{}/bulan)", body.nominal, k.nama, body.cicilan_per_bulan)).await;
    Ok(Json(svc::kasbon_response(&repo, &dibuat).await?))
}

pub async fn update_kasbon(State(st): State<AppState>, user: AuthUser, Path(raw): Path<String>, ValidJson(body): ValidJson<KasbonUpdateInput>) -> AppResult<Json<KasbonResponse>> {
    wajib_hr_manajer(&user)?;
    let id = validasi::parse_id(&raw, "id kasbon")?;
    validasi::validasi_kasbon_update(&body)?;
    let repo = KlaimRepository::new(st.db.clone());
    let existing = repo.find_kasbon(id).await?
        .ok_or_else(|| AppError::not_found("kasbon tidak ditemukan"))?;
    if existing.status != "AKTIF" {
        return Err(AppError::bad("hanya kasbon AKTIF yang dapat diubah"));
    }
    let sisa = existing.nominal - repo.total_terbayar(id).await?;
    if sisa > 0 && body.cicilan_per_bulan > sisa {
        return Err(AppError::bad("cicilan_per_bulan tidak boleh melebihi sisa kasbon"));
    }
    let diubah = repo.update_kasbon(id, body.cicilan_per_bulan, body.keterangan.as_deref(), &sekarang()).await?
        .ok_or_else(|| AppError::not_found("kasbon tidak ditemukan"))?;
    audit::catat(&AuditRepository::new(st.db.clone()), Some(&user), "UBAH", "kasbon", Some(diubah.id),
        format!("Mengubah cicilan kasbon #{} menjadi Rp{}/bulan", id, body.cicilan_per_bulan)).await;
    Ok(Json(svc::kasbon_response(&repo, &diubah).await?))
}

pub async fn batalkan_kasbon(State(st): State<AppState>, user: AuthUser, Path(raw): Path<String>) -> AppResult<Json<KasbonResponse>> {
    wajib_hr_manajer(&user)?;
    let id = validasi::parse_id(&raw, "id kasbon")?;
    let repo = KlaimRepository::new(st.db.clone());
    let existing = repo.find_kasbon(id).await?
        .ok_or_else(|| AppError::not_found("kasbon tidak ditemukan"))?;
    if existing.status != "AKTIF" {
        return Err(AppError::bad("hanya kasbon AKTIF yang dapat dibatalkan"));
    }
    if repo.total_terbayar(id).await? > 0 {
        return Err(AppError::bad("kasbon yang sudah memiliki pembayaran tidak dapat dibatalkan"));
    }
    let diubah = repo.set_status_kasbon(id, "DIBATALKAN", &sekarang()).await?
        .ok_or_else(|| AppError::not_found("kasbon tidak ditemukan"))?;
    audit::catat(&AuditRepository::new(st.db.clone()), Some(&user), "STATUS", "kasbon", Some(diubah.id),
        format!("Kasbon #{} untuk {} dibatalkan", id, diubah.nama_snapshot.clone().unwrap_or_default())).await;
    Ok(Json(svc::kasbon_response(&repo, &diubah).await?))
}

/// DELETE klaim/kasbon secara eksplisit 405: keduanya berelasi
/// dengan payroll — klaim dibatalkan lewat status, kasbon
/// dibatalkan/lunas, tidak dihapus.
pub async fn hapus_tidak_didukung() -> axum::response::Response {
    use axum::response::IntoResponse;
    AppError::respons(axum::http::StatusCode::METHOD_NOT_ALLOWED, "METHOD_NOT_ALLOWED",
        "Klaim & kasbon tidak dapat dihapus. Klaim dibatalkan lewat perubahan status; kasbon dibatalkan sebelum ada pembayaran.")
        .into_response()
}
