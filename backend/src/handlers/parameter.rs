//! PENGATURAN PARAMETER (migrasi 007, Rancangan Bab 3).
//!
//! - GET /parameter: semua pengguna login — nilai efektif hari ini
//!   per kunci + penanda penyimpangan dari regulasi.
//! - PUT /parameter/:kunci: HANYA Admin HR; membuat BARIS VERSI BARU
//!   (tidak menimpa), divalidasi terhadap rentang sah kunci itu;
//!   alasan perubahan wajib dicatat.
//! - GET /parameter/riwayat: seluruh riwayat versi semua kunci.
//! - GET /parameter/referensi: tabel referensi pajak (PTKP, Pasal
//!   17, TER A/B/C) sebagai data.
use crate::auth::AuthUser;
use crate::error::{AppError, AppResult, ValidJson};
use crate::models::{ParameterResponse, ParameterUpdateInput, ReferensiPajakResponse};
use crate::repositories::ParameterRepository;
use crate::services::{parameter as svc, validasi};
use crate::AppState;
use axum::{extract::{Path, State}, Json};
use chrono::Local;

fn resp(m: crate::entities::parameter_sistem::Model) -> ParameterResponse {
    let menyimpang = svc::menyimpang(&m);
    ParameterResponse {
        id: m.id, kunci: m.kunci, nilai: m.nilai, satuan: m.satuan,
        kelompok: m.kelompok, label: m.label, jenis: m.jenis,
        nilai_regulasi: m.nilai_regulasi, sumber_regulasi: m.sumber_regulasi,
        min_sah: m.min_sah, maks_sah: m.maks_sah,
        berlaku_mulai: m.berlaku_mulai, alasan: m.alasan,
        diubah_oleh_nama: m.diubah_oleh_nama, dibuat_pada: m.dibuat_pada,
        menyimpang_regulasi: menyimpang,
    }
}

fn hari_ini() -> String { Local::now().format("%Y-%m-%d").to_string() }

pub async fn list(State(st): State<AppState>, _u: AuthUser) -> AppResult<Json<Vec<ParameterResponse>>> {
    let repo = ParameterRepository::new(st.db.clone());
    let hari = hari_ini();
    let mut out = Vec::new();
    for kunci in repo.list_kunci().await? {
        if let Some(m) = svc::baris_efektif(&st.db, &kunci, &hari).await? {
            out.push(resp(m));
        }
    }
    Ok(Json(out))
}

#[derive(serde::Deserialize)]
pub struct RiwayatQuery { pub kunci: Option<String> }

pub async fn riwayat(State(st): State<AppState>, _u: AuthUser, crate::error::ValidQuery(q): crate::error::ValidQuery<RiwayatQuery>) -> AppResult<Json<Vec<ParameterResponse>>> {
    let repo = ParameterRepository::new(st.db.clone());
    let mut out = Vec::new();
    for m in repo.list_riwayat().await? {
        if let Some(k) = &q.kunci {
            if &m.kunci != k { continue; }
        }
        out.push(resp(m));
    }
    Ok(Json(out))
}

pub async fn referensi(State(st): State<AppState>, _u: AuthUser) -> AppResult<Json<ReferensiPajakResponse>> {
    let repo = ParameterRepository::new(st.db.clone());
    Ok(Json(ReferensiPajakResponse {
        ptkp: repo.list_ptkp().await?,
        pasal17: repo.list_pasal17().await?,
        ter: repo.list_semua_ter().await?,
    }))
}

/// Ubah parameter: hanya Admin HR. Membuat versi baru yang berlaku
/// mulai tanggal yang diminta (bawaan hari ini); metadata definisi
/// (satuan/kelompok/label/jenis/regulasi/rentang) diwarisi dari
/// versi terbaru kunci itu.
pub async fn update(State(st): State<AppState>, user: AuthUser, Path(kunci): Path<String>, ValidJson(body): ValidJson<ParameterUpdateInput>) -> AppResult<Json<ParameterResponse>> {
    if user.peran != "Admin HR" {
        return Err(AppError::Forbidden("hanya Admin HR yang boleh mengubah parameter sistem".into()));
    }
    // Parameter TEKS (migrasi 024): lembur.mode adalah enum teks,
    // bukan angka — divalidasi & disimpan sebagai teks.
    if kunci == "lembur.mode" {
        return update_mode_lembur(st, user, body).await;
    }
    let nilai = validasi::validasi_parameter_update(&body.nilai, &body.berlaku_mulai, &body.alasan)?;
    let repo = ParameterRepository::new(st.db.clone());
    let versi = repo.list_versi(&kunci).await?;
    let definisi = versi.first()
        .ok_or_else(|| AppError::not_found("parameter tidak ditemukan"))?;
    // Validasi rentang sah kunci (dari definisinya).
    if let Some(min) = definisi.min_sah {
        if nilai < min { return Err(AppError::bad(format!("nilai parameter {} tidak boleh kurang dari {}", kunci, min))); }
    }
    if let Some(maks) = definisi.maks_sah {
        if nilai > maks { return Err(AppError::bad(format!("nilai parameter {} tidak boleh lebih dari {}", kunci, maks))); }
    }
    // Kelas JKK perusahaan harus bilangan bulat 1-5.
    if kunci == "bpjs_tk.jkk.kelas_perusahaan" && (nilai.fract() != 0.0 || !(1.0..=5.0).contains(&nilai)) {
        return Err(AppError::bad("kelas JKK perusahaan harus bilangan bulat 1-5"));
    }
    let berlaku = body.berlaku_mulai.clone().unwrap_or_else(hari_ini);
    let dibuat = Local::now().format("%Y-%m-%dT%H:%M:%S").to_string();
    let nilai_teks = if nilai.fract() == 0.0 && nilai.abs() < 1e15 {
        format!("{}", nilai as i64)
    } else {
        format!("{}", nilai)
    };
    let nilai_lama = definisi.nilai.clone();
    let baru = repo.insert_versi(
        &kunci, &nilai_teks, &definisi.satuan, &definisi.kelompok, &definisi.label,
        &definisi.jenis, definisi.nilai_regulasi.as_deref(), definisi.sumber_regulasi.as_deref(),
        definisi.min_sah, definisi.maks_sah, &berlaku, Some(body.alasan.trim()),
        Some(user.id), Some(&user.nama), &dibuat,
    ).await?;
    crate::services::audit::catat(&crate::repositories::AuditRepository::new(st.db.clone()), Some(&user),
        "UBAH", "parameter", None,
        format!("Parameter {} diubah dari {} menjadi {} (berlaku {}, alasan: {})", kunci, nilai_lama, nilai_teks, berlaku, body.alasan.trim())).await;
    Ok(Json(resp(baru)))
}

/// PUT /parameter/lembur.mode — versi baru parameter TEKS mode
/// lembur (PERINTAH/PENGAJUAN/HIBRIDA). Selain kunci ini semua
/// parameter bernilai angka (jalur update di atas).
async fn update_mode_lembur(st: AppState, user: AuthUser, body: ParameterUpdateInput) -> AppResult<Json<ParameterResponse>> {
    let mode = body.nilai.trim().to_uppercase();
    if !["PERINTAH", "PENGAJUAN", "HIBRIDA"].contains(&mode.as_str()) {
        return Err(AppError::bad("nilai lembur.mode harus salah satu dari PERINTAH, PENGAJUAN, atau HIBRIDA"));
    }
    if body.alasan.trim().is_empty() || body.alasan.chars().count() > 255 {
        return Err(AppError::bad("alasan perubahan wajib diisi (maksimal 255 karakter)"));
    }
    if let Some(b) = &body.berlaku_mulai { validasi::validasi_tanggal(b, "berlaku_mulai")?; }
    let repo = ParameterRepository::new(st.db.clone());
    let versi = repo.list_versi("lembur.mode").await?;
    let definisi = versi.first()
        .ok_or_else(|| AppError::not_found("parameter tidak ditemukan"))?;
    let berlaku = body.berlaku_mulai.clone().unwrap_or_else(hari_ini);
    let dibuat = Local::now().format("%Y-%m-%dT%H:%M:%S").to_string();
    let nilai_lama = definisi.nilai.clone();
    let baru = repo.insert_versi(
        "lembur.mode", &mode, &definisi.satuan, &definisi.kelompok, &definisi.label,
        &definisi.jenis, definisi.nilai_regulasi.as_deref(), definisi.sumber_regulasi.as_deref(),
        definisi.min_sah, definisi.maks_sah, &berlaku, Some(body.alasan.trim()),
        Some(user.id), Some(&user.nama), &dibuat,
    ).await?;
    crate::services::audit::catat(&crate::repositories::AuditRepository::new(st.db.clone()), Some(&user),
        "UBAH", "parameter", None,
        format!("Parameter lembur.mode diubah dari {} menjadi {} (berlaku {}, alasan: {})", nilai_lama, mode, berlaku, body.alasan.trim())).await;
    Ok(Json(resp(baru)))
}
