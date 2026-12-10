//! KONTRAK KERJA (migrasi 011, Rancangan Bab 6): CRUD dengan
//! snapshot gaji/jabatan/divisi, akhiri kontrak (kompensasi PKWT
//! dihitung server & disimpan), perpanjang (baris baru tertaut),
//! konversi PKWT -> PKWTT, dan ringkasan segera berakhir untuk
//! widget dashboard. Kontrak TIDAK dihapus (405).
use crate::auth::AuthUser;
use crate::error::{AppError, AppResult, ValidJson, ValidQuery};
use crate::handlers::nama_karyawan;
use crate::models::{KontrakInput, KontrakPerpanjangInput, KontrakResponse};
use crate::repositories::{KaryawanRepository, KontrakRepository};
use crate::services::{kontrak as svc, parameter as svc_param, validasi};
use crate::AppState;
use axum::{extract::{Path, State}, Json};
use chrono::Local;
use serde::Deserialize;

#[derive(Deserialize)]
pub struct ListQuery { pub karyawan_id: Option<i32>, pub jenis: Option<String>, pub status: Option<String> }
#[derive(Deserialize)]
pub struct StatusInput { pub status: String }

fn sekarang() -> String { Local::now().format("%Y-%m-%dT%H:%M:%S").to_string() }
fn hari_ini() -> String { Local::now().format("%Y-%m-%d").to_string() }

async fn pembagi_kompensasi(st: &AppState) -> f64 {
    svc_param::nilai_f64(&st.db, "pkwt.kompensasi.pembagi", &hari_ini()).await.unwrap_or(12.0)
}

async fn resp(st: &AppState, k: crate::entities::kontrak::Model) -> KontrakResponse {
    let master = KaryawanRepository::new(st.db.clone()).find_by_id(k.karyawan_id).await.ok().flatten();
    let nama = match &k.nama_snapshot { Some(n) if !n.is_empty() => n.clone(), _ => nama_karyawan(st, k.karyawan_id).await };
    let divisi = match &k.divisi_snapshot { Some(d) if !d.is_empty() => d.clone(), _ => master.as_ref().map(|m| m.divisi.clone()).unwrap_or_default() };
    let jabatan = match &k.jabatan_snapshot { Some(j) if !j.is_empty() => j.clone(), _ => master.as_ref().map(|m| m.jabatan.clone()).unwrap_or_default() };
    svc::respons(&k, nama, divisi, jabatan, &hari_ini(), pembagi_kompensasi(st).await)
}

fn wajib_hr_manajer(user: &AuthUser) -> AppResult<()> {
    if user.peran != "Admin HR" && user.peran != "Manajer" {
        return Err(AppError::Forbidden("hanya Admin HR atau Manajer yang boleh mengelola kontrak kerja".into()));
    }
    Ok(())
}

pub async fn list(State(st): State<AppState>, user: AuthUser, ValidQuery(q): ValidQuery<ListQuery>) -> AppResult<Json<Vec<KontrakResponse>>> {
    if let Some(j) = &q.jenis { if !j.is_empty() { validasi::validasi_jenis_kontrak(j)?; } }
    if let Some(s) = &q.status { if !s.is_empty() { validasi::validasi_status_kontrak(s)?; } }
    if let Some(k) = q.karyawan_id { validasi::validasi_id(k, "karyawan_id")?; }
    // Self-service: peran Karyawan hanya melihat kontraknya sendiri
    // (baris kontrak memuat snapshot gaji pokok).
    let filter_karyawan = if user.peran == "Karyawan" { user.karyawan_id } else { q.karyawan_id };
    let repo = KontrakRepository::new(st.db.clone());
    let mut out = Vec::new();
    for k in repo.list(filter_karyawan, q.jenis.as_deref(), q.status.as_deref()).await? {
        out.push(resp(&st, k).await);
    }
    Ok(Json(out))
}

pub async fn get_one(State(st): State<AppState>, user: AuthUser, Path(raw): Path<String>) -> AppResult<Json<KontrakResponse>> {
    let id = validasi::parse_id(&raw, "id kontrak")?;
    let k = KontrakRepository::new(st.db.clone()).find_by_id(id).await?
        .ok_or_else(|| AppError::not_found("kontrak tidak ditemukan"))?;
    if user.peran == "Karyawan" && user.karyawan_id != Some(k.karyawan_id) {
        return Err(AppError::Forbidden("kontrak ini bukan milik Anda".into()));
    }
    Ok(Json(resp(&st, k).await))
}

/// Ringkasan kontrak Berjalan yang berakhir dalam `hari` hari ke
/// depan (bawaan 30) — sumber widget dashboard & halaman kontrak.
pub async fn segera_berakhir(State(st): State<AppState>, user: AuthUser) -> AppResult<Json<Vec<KontrakResponse>>> {
    wajib_hr_manajer(&user)?;
    let repo = KontrakRepository::new(st.db.clone());
    let batas = (Local::now().date_naive() + chrono::Duration::days(30)).format("%Y-%m-%d").to_string();
    let mut out = Vec::new();
    for k in repo.list_segera_berakhir(&batas).await? { out.push(resp(&st, k).await); }
    Ok(Json(out))
}

pub async fn create(State(st): State<AppState>, user: AuthUser, ValidJson(body): ValidJson<KontrakInput>) -> AppResult<Json<KontrakResponse>> {
    wajib_hr_manajer(&user)?;
    validasi::validasi_kontrak(&body)?;
    let k = KaryawanRepository::new(st.db.clone()).find_by_id(body.karyawan_id).await?
        .ok_or_else(|| AppError::not_found("karyawan tidak ditemukan"))?;
    let repo = KontrakRepository::new(st.db.clone());
    let dibuat = repo.create(
        k.id, &body.jenis, &body.nomor_kontrak, &body.tanggal_mulai,
        body.tanggal_selesai.as_deref(), body.masa_percobaan_bulan,
        k.gaji_pokok, &k.jabatan, &k.divisi, &k.nama, None,
        body.catatan.as_deref(), &sekarang(),
    ).await?;
    crate::services::audit::catat(&crate::repositories::AuditRepository::new(st.db.clone()), Some(&user),
        "BUAT", "kontrak", Some(dibuat.id),
        format!("Membuat kontrak {} {} untuk {}", dibuat.jenis, dibuat.nomor_kontrak, k.nama)).await;
    Ok(Json(resp(&st, dibuat).await))
}

/// Ubah status kontrak: Berakhir (PKWT: kompensasi dihitung &
/// disimpan), Diperpanjang tidak lewat sini (memakai endpoint
/// perpanjang agar baris baru tertaut dibuat), Dikonversi untuk
/// PKWT -> PKWTT (membuat baris PKWTT baru tertaut juga).
pub async fn update_status(State(st): State<AppState>, user: AuthUser, Path(raw): Path<String>, ValidJson(body): ValidJson<StatusInput>) -> AppResult<Json<KontrakResponse>> {
    let id = validasi::parse_id(&raw, "id kontrak")?;
    validasi::validasi_status_kontrak(&body.status)?;
    if body.status == "Berjalan" || body.status == "Diperpanjang" {
    wajib_hr_manajer(&user)?;
        return Err(AppError::bad("status Berjalan/Diperpanjang tidak dapat ditetapkan langsung; gunakan buat kontrak atau perpanjang"));
    }
    let repo = KontrakRepository::new(st.db.clone());
    let existing = repo.find_by_id(id).await?
        .ok_or_else(|| AppError::not_found("kontrak tidak ditemukan"))?;
    if existing.status != "Berjalan" {
        return Err(AppError::bad("kontrak ini sudah berstatus akhir dan tidak dapat diubah lagi"));
    }
    if body.status == "Berakhir" {
        let kompensasi = if existing.jenis == "PKWT" {
            let akhir = existing.tanggal_selesai.clone().unwrap_or_else(hari_ini);
            let masa = svc::masa_kerja_bulan(&existing.tanggal_mulai, &akhir);
            Some(svc::hitung_kompensasi(masa, existing.gaji_pokok_snapshot, pembagi_kompensasi(&st).await))
        } else { None };
        let k = repo.update_status(id, "Berakhir", kompensasi, &sekarang()).await?
            .ok_or_else(|| AppError::not_found("kontrak tidak ditemukan"))?;
        crate::services::audit::catat(&crate::repositories::AuditRepository::new(st.db.clone()), Some(&user),
            "STATUS", "kontrak", Some(k.id),
            format!("Kontrak {} diakhiri (kompensasi: {})", k.nomor_kontrak,
                kompensasi.map(|v| v.to_string()).unwrap_or_else(|| "-".to_string()))).await;
        return Ok(Json(resp(&st, k).await));
    }
    // Dikonversi: baris lama Dikonversi + baris PKWTT baru tertaut.
    let karyawan = KaryawanRepository::new(st.db.clone()).find_by_id(existing.karyawan_id).await?;
    let (nama, divisi, jabatan, gaji) = match &karyawan {
        Some(m) => (m.nama.clone(), m.divisi.clone(), m.jabatan.clone(), m.gaji_pokok),
        None => (
            existing.nama_snapshot.clone().unwrap_or_default(),
            existing.divisi_snapshot.clone().unwrap_or_default(),
            existing.jabatan_snapshot.clone().unwrap_or_default(),
            existing.gaji_pokok_snapshot,
        ),
    };
    repo.update_status(id, "Dikonversi", None, &sekarang()).await?;
    let nomor_baru = format!("{}-PKWTT", existing.nomor_kontrak);
    let baru = repo.create(
        existing.karyawan_id, "PKWTT", &nomor_baru, &hari_ini(), None, None,
        gaji, &jabatan, &divisi, &nama, Some(id),
        Some("Konversi dari kontrak PKWT"), &sekarang(),
    ).await?;
    crate::services::audit::catat(&crate::repositories::AuditRepository::new(st.db.clone()), Some(&user),
        "STATUS", "kontrak", Some(existing.id),
        format!("Kontrak {} dikonversi menjadi PKWTT {}", existing.nomor_kontrak, baru.nomor_kontrak)).await;
    Ok(Json(resp(&st, baru).await))
}

/// Perpanjang kontrak: baris lama -> Diperpanjang; baris baru
/// (jenis sama) tertaut lewat kontrak_sebelumnya_id.
pub async fn perpanjang(State(st): State<AppState>, user: AuthUser, Path(raw): Path<String>, ValidJson(body): ValidJson<KontrakPerpanjangInput>) -> AppResult<Json<KontrakResponse>> {
    let id = validasi::parse_id(&raw, "id kontrak")?;
    let selesai_baru = validasi::validasi_tanggal(&body.tanggal_selesai_baru, "tanggal_selesai_baru")?;
    let repo = KontrakRepository::new(st.db.clone());
    let existing = repo.find_by_id(id).await?
        .ok_or_else(|| AppError::not_found("kontrak tidak ditemukan"))?;
    if existing.status != "Berjalan" {
    wajib_hr_manajer(&user)?;
        return Err(AppError::bad("hanya kontrak berstatus Berjalan yang dapat diperpanjang"));
    }
    // Kontrak baru mulai sehari setelah kontrak lama selesai (atau
    // hari ini bila kontrak lama tanpa tanggal selesai, mis. PKWTT).
    let mulai_baru = match &existing.tanggal_selesai {
        Some(s) => {
            let lama = validasi::validasi_tanggal(s, "tanggal_selesai")?;
            if selesai_baru <= lama {
                return Err(AppError::bad("tanggal_selesai_baru harus setelah tanggal selesai kontrak lama"));
            }
            (lama + chrono::Duration::days(1)).format("%Y-%m-%d").to_string()
        }
        None => hari_ini(),
    };
    let nomor_baru = body.nomor_kontrak_baru.as_ref().map(|n| n.trim().to_string())
        .filter(|n| !n.is_empty())
        .unwrap_or_else(|| format!("{}-P", existing.nomor_kontrak));
    let karyawan = KaryawanRepository::new(st.db.clone()).find_by_id(existing.karyawan_id).await?;
    let (nama, divisi, jabatan, gaji) = match &karyawan {
        Some(m) => (m.nama.clone(), m.divisi.clone(), m.jabatan.clone(), m.gaji_pokok),
        None => (
            existing.nama_snapshot.clone().unwrap_or_default(),
            existing.divisi_snapshot.clone().unwrap_or_default(),
            existing.jabatan_snapshot.clone().unwrap_or_default(),
            existing.gaji_pokok_snapshot,
        ),
    };
    repo.update_status(id, "Diperpanjang", None, &sekarang()).await?;
    let selesai_baru_str = selesai_baru.format("%Y-%m-%d").to_string();
    let baru = repo.create(
        existing.karyawan_id, &existing.jenis, &nomor_baru, &mulai_baru,
        Some(&selesai_baru_str), None, gaji, &jabatan, &divisi, &nama,
        Some(id), body.catatan.as_deref(), &sekarang(),
    ).await?;
    crate::services::audit::catat(&crate::repositories::AuditRepository::new(st.db.clone()), Some(&user),
        "PERPANJANG", "kontrak", Some(existing.id),
        format!("Kontrak {} diperpanjang menjadi {}", existing.nomor_kontrak, baru.nomor_kontrak)).await;
    Ok(Json(resp(&st, baru).await))
}

/// DELETE kontrak secara eksplisit 405: kontrak adalah dokumen
/// hukum berelasi — tidak dihapus, statusnya yang berubah.
pub async fn hapus_tidak_didukung() -> axum::response::Response {
    use axum::response::IntoResponse;
    AppError::respons(axum::http::StatusCode::METHOD_NOT_ALLOWED, "METHOD_NOT_ALLOWED",
        "Kontrak kerja tidak dapat dihapus. Gunakan perubahan status (Berakhir/Diperpanjang/Dikonversi).")
        .into_response()
}
