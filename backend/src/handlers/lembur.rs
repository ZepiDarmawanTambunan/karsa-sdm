//! LEMBUR (migrasi 009, Rancangan Bab 5): pengajuan dengan hitung
//! snapshot server, persetujuan berjenjang (migrasi 012), realisasi
//! jam aktual saat persetujuan final, dan peringatan batas
//! jam hari/minggu dari parameter. Lembur TIDAK dihapus (405).
use crate::auth::AuthUser;
use crate::error::{AppError, AppResult, ValidJson, ValidQuery};
use crate::handlers::nama_karyawan;
use crate::models::{LemburInput, LemburResponse, LemburSegmenItem, PengajuanStatusInput};
use crate::repositories::{JamKerjaRepository, KaryawanRepository, KomponenRepository, LemburRepository, RosterRepository};
use crate::services::{lembur as svc, parameter as svc_param, persetujuan, validasi};
use crate::AppState;
use axum::{extract::{Path, State}, Json};
use chrono::{Datelike, Local, NaiveDate};
use serde::Deserialize;

#[derive(Deserialize)]
pub struct ListQuery { pub karyawan_id: Option<i32>, pub status: Option<String>, pub periode: Option<String> }

fn sekarang() -> String { Local::now().format("%Y-%m-%dT%H:%M:%S").to_string() }

/// Pola hari libur karyawan pada tanggal itu: roster shift ->
/// 6_HARI; pola TETAP perusahaan dari hari_kerja-nya (mengandung
/// Sabtu -> 6_HARI, selain itu 5_HARI); bawaan perusahaan 5_HARI.
async fn pola_karyawan(st: &AppState, karyawan_id: i32, tanggal: &str) -> String {
    let roster_repo = RosterRepository::new(st.db.clone());
    if let Ok(Some(_)) = roster_repo.find_by_karyawan_tanggal(karyawan_id, tanggal).await {
        return "6_HARI".to_string();
    }
    let jam_repo = JamKerjaRepository::new(st.db.clone());
    if let Ok(Some(tetap)) = jam_repo.find_tetap_aktif().await {
        if let Some(hk) = &tetap.hari_kerja {
            if hk.split(',').any(|h| h.trim() == "6") { return "6_HARI".to_string(); }
        }
    }
    "5_HARI".to_string()
}

/// Komponen upah karyawan yang sudah dinominalkan untuk dasar
/// lembur: mengembalikan (tunjangan_tetap, total_penghasilan) —
/// total memuat pokok + semua komponen PENGHASILAN aktif (tetap &
/// tidak tetap; basis OTOMATIS/lembur tidak dihitung).
async fn komponen_upah(st: &AppState, karyawan_id: i32, gaji_pokok: i64) -> (i64, i64) {
    let repo = KomponenRepository::new(st.db.clone());
    let mut tetap = 0i64;
    let mut total = gaji_pokok;
    if let Ok(penugasan) = repo.list_penugasan(karyawan_id).await {
        for t in penugasan {
            if !t.aktif { continue; }
            let Ok(Some(def)) = repo.find_by_id(t.komponen_id).await else { continue };
            if !def.aktif || def.jenis != "PENGHASILAN" { continue; }
            let nilai = match def.basis.as_str() {
                "NOMINAL" => t.nilai_nominal_override.or(def.nilai_nominal).unwrap_or(0),
                "PERSEN_POKOK" => {
                    let p = t.nilai_persen_override.or(def.nilai_persen).unwrap_or(0.0);
                    (gaji_pokok as f64 * p / 100.0).round() as i64
                }
                "PERSEN_BRUTO" => {
                    let p = t.nilai_persen_override.or(def.nilai_persen).unwrap_or(0.0);
                    (gaji_pokok as f64 * p / 100.0).round() as i64
                }
                "MANUAL" => t.nilai_nominal_override.unwrap_or(0),
                _ => 0,
            };
            total += nilai;
            if def.tetap { tetap += nilai; }
        }
    }
    (tetap, total)
}

async fn resp(st: &AppState, l: crate::entities::lembur::Model) -> LemburResponse {
    let repo = LemburRepository::new(st.db.clone());
    let segmen = repo.list_segmen(l.id).await.unwrap_or_default()
        .iter().map(|s| LemburSegmenItem { pengali: s.pengali, jam: s.jam, jumlah: s.jumlah }).collect();
    let nama = match &l.nama_snapshot { Some(n) if !n.is_empty() => n.clone(), _ => nama_karyawan(st, l.karyawan_id).await };
    let divisi = match &l.divisi_snapshot { Some(d) if !d.is_empty() => d.clone(), _ => KaryawanRepository::new(st.db.clone()).find_by_id(l.karyawan_id).await.ok().flatten().map(|k| k.divisi).unwrap_or_default() };
    // Peringatan batas hanya untuk baris yang masih menunggu.
    let mut peringatan = None;
    if persetujuan::sedang_menunggu(&l.status) {
        if let Ok(konteks) = svc_param::konteks_lembur(&st.db, &l.tanggal).await {
            let mut pesan: Vec<String> = Vec::new();
            if l.total_jam > konteks.maks_jam_hari {
                pesan.push(format!("jam lembur {} melebihi batas per hari ({} jam)", l.total_jam, konteks.maks_jam_hari));
            }
            if let Ok(tgl) = NaiveDate::parse_from_str(&l.tanggal, "%Y-%m-%d") {
                let senin = tgl - chrono::Duration::days(tgl.weekday().num_days_from_monday() as i64);
                let minggu = senin + chrono::Duration::days(6);
                if let Ok(total) = repo.total_jam_rentang(l.karyawan_id, &senin.format("%Y-%m-%d").to_string(), &minggu.format("%Y-%m-%d").to_string(), None).await {
                    if total > konteks.maks_jam_minggu {
                        pesan.push(format!("total lembur minggu itu {} jam melebihi batas per minggu ({} jam)", total, konteks.maks_jam_minggu));
                    }
                }
            }
            if !pesan.is_empty() { peringatan = Some(pesan.join("; ")); }
        }
    }
    LemburResponse {
        id: l.id, karyawan_id: l.karyawan_id, karyawan_nama: nama, divisi,
        tanggal: l.tanggal, jam_mulai: l.jam_mulai, jam_selesai: l.jam_selesai,
        jenis: l.jenis, alasan: l.alasan, status: l.status.clone(),
        status_label: persetujuan::label_status(&l.status),
        total_jam: l.total_jam, upah_sejam: l.upah_sejam_snapshot,
        dasar_upah: l.dasar_upah_snapshot, total_upah: l.total_upah,
        pola: l.pola_snapshot, masuk_payroll: l.masuk_payroll, payroll_id: l.payroll_id,
        segmen, dibuat_pada: l.dibuat_pada, peringatan,
    }
}

pub async fn list(State(st): State<AppState>, user: AuthUser, ValidQuery(q): ValidQuery<ListQuery>) -> AppResult<Json<Vec<LemburResponse>>> {
    if let Some(s) = &q.status { if !s.is_empty() { validasi::validasi_status_lembur(s)?; } }
    if let Some(p) = &q.periode { if !p.is_empty() { validasi::validasi_periode(p, "periode")?; } }
    if let Some(k) = q.karyawan_id { validasi::validasi_id(k, "karyawan_id")?; }
    // Self-service: peran Karyawan hanya melihat lemburnya sendiri.
    let filter = if user.peran == "Karyawan" { user.karyawan_id } else { q.karyawan_id };
    let repo = LemburRepository::new(st.db.clone());
    let mut out = Vec::new();
    for l in repo.list(filter, q.status.as_deref(), q.periode.as_deref()).await? {
        out.push(resp(&st, l).await);
    }
    Ok(Json(out))
}

pub async fn get_one(State(st): State<AppState>, _u: AuthUser, Path(raw): Path<String>) -> AppResult<Json<LemburResponse>> {
    let id = validasi::parse_id(&raw, "id lembur")?;
    let l = LemburRepository::new(st.db.clone()).find_by_id(id).await?
        .ok_or_else(|| AppError::not_found("pengajuan lembur tidak ditemukan"))?;
    Ok(Json(resp(&st, l).await))
}

pub async fn create(State(st): State<AppState>, user: AuthUser, ValidJson(body): ValidJson<LemburInput>) -> AppResult<Json<LemburResponse>> {
    validasi::validasi_lembur(&body)?;
    // Self-service: akun Karyawan hanya mengajukan untuk dirinya.
    if user.peran == "Karyawan" && user.karyawan_id != Some(body.karyawan_id) {
        return Err(AppError::Forbidden("akun Karyawan hanya dapat mengajukan lembur untuk dirinya sendiri".into()));
    }
    let k = KaryawanRepository::new(st.db.clone()).find_by_id(body.karyawan_id).await?
        .ok_or_else(|| AppError::not_found("karyawan tidak ditemukan"))?;
    if k.status == "Nonaktif" {
        return Err(AppError::bad("karyawan berstatus Nonaktif tidak dapat mengajukan lembur baru; aktifkan kembali terlebih dahulu"));
    }
    let konteks = svc_param::konteks_lembur(&st.db, &body.tanggal).await?;
    let total_jam = svc::durasi_jam(&body.jam_mulai, &body.jam_selesai)
        .ok_or_else(|| AppError::bad("jam_mulai/jam_selesai tidak valid"))?;
    let (tetap, total_upah) = komponen_upah(&st, k.id, k.gaji_pokok).await;
    let dasar = svc::dasar_upah_sebulan(k.gaji_pokok, tetap, total_upah, konteks.dasar_min_persen);
    let pola = pola_karyawan(&st, k.id, &body.tanggal).await;
    let hasil = svc::hitung_lembur(dasar, total_jam, &body.jenis, &pola, &konteks);
    let segmen: Vec<(f64, f64, i64)> = hasil.segmen.iter().map(|s| (s.pengali, s.jam, s.jumlah)).collect();
    let repo = LemburRepository::new(st.db.clone());
    let l = repo.create(
        k.id, &body.tanggal, &body.jam_mulai, &body.jam_selesai, &body.jenis,
        body.alasan.as_deref().unwrap_or(""), persetujuan::status_awal(k.atasan_id),
        hasil.total_jam, hasil.upah_sejam, hasil.dasar_upah, hasil.total_upah,
        Some(&pola), &segmen, &k.nama, &k.divisi, &sekarang(),
    ).await?;
    Ok(Json(resp(&st, l).await))
}

pub async fn update_status(State(st): State<AppState>, user: AuthUser, Path(raw): Path<String>, ValidJson(body): ValidJson<PengajuanStatusInput>) -> AppResult<Json<LemburResponse>> {
    let id = validasi::parse_id(&raw, "id lembur")?;
    validasi::validasi_aksi_pengajuan(&body.status)?;
    if let Some(j) = body.jam_realisasi { validasi::validasi_jam_realisasi(j)?; }
    let repo = LemburRepository::new(st.db.clone());
    let existing = repo.find_by_id(id).await?
        .ok_or_else(|| AppError::not_found("lembur tidak ditemukan"))?;
    if !persetujuan::sedang_menunggu(&existing.status) {
        return Err(AppError::bad("pengajuan lembur ini sudah berstatus akhir dan tidak dapat diproses lagi"));
    }
    let k = KaryawanRepository::new(st.db.clone()).find_by_id(existing.karyawan_id).await?;
    let atasan_id = k.as_ref().and_then(|k| k.atasan_id);
    if body.status == "Dibatalkan" {
        if !persetujuan::boleh_batalkan(&user, existing.karyawan_id) {
            return Err(AppError::Forbidden("hanya pemilik pengajuan, atasan, atau Admin HR/Manajer yang boleh membatalkan lembur".into()));
        }
    } else if !persetujuan::boleh_proses(&user, &existing.status, atasan_id) {
        return Err(AppError::Forbidden("anda tidak berhak memproses lembur pada tingkat persetujuan ini".into()));
    }
    let target = persetujuan::status_berikut(&existing.status, &body.status)
        .ok_or_else(|| AppError::bad("transisi status tidak sah"))?;
    // Realisasi: pada persetujuan FINAL, jam aktual (bila diberikan)
    // menggantikan jam pengajuan dan hitungan dihitung ulang dari
    // dasar upah snapshot dengan konteks parameter tanggal lembur.
    if target == persetujuan::DISETUJUI {
        if let Some(jam) = body.jam_realisasi {
            let konteks = svc_param::konteks_lembur(&st.db, &existing.tanggal).await?;
            let pola = existing.pola_snapshot.clone().unwrap_or_else(|| "5_HARI".to_string());
            let hasil = svc::hitung_lembur(existing.dasar_upah_snapshot, jam, &existing.jenis, &pola, &konteks);
            repo.update_hitung(id, hasil.total_jam, hasil.upah_sejam, hasil.total_upah, &sekarang()).await?;
            let segmen: Vec<(f64, f64, i64)> = hasil.segmen.iter().map(|s| (s.pengali, s.jam, s.jumlah)).collect();
            repo.ganti_segmen(id, &segmen).await?;
        }
    }
    let l = repo.update_status(id, target, &sekarang()).await?
        .ok_or_else(|| AppError::not_found("lembur tidak ditemukan"))?;
    crate::services::audit::catat(&crate::repositories::AuditRepository::new(st.db.clone()), Some(&user),
        "KEPUTUSAN", "lembur", Some(l.id),
        format!("Lembur #{} {} -> {} oleh {}", l.id, existing.status, l.status, user.nama)).await;
    Ok(Json(resp(&st, l).await))
}

/// DELETE lembur secara eksplisit 405: pengajuan tidak dihapus —
/// diarahkan ke status Ditolak/Dibatalkan agar riwayat tetap ada.
pub async fn hapus_tidak_didukung() -> axum::response::Response {
    use axum::response::IntoResponse;
    AppError::respons(axum::http::StatusCode::METHOD_NOT_ALLOWED, "METHOD_NOT_ALLOWED",
        "Pengajuan lembur tidak dapat dihapus. Gunakan perubahan status menjadi Ditolak atau Dibatalkan.")
        .into_response()
}
