//! LEMBUR (migrasi 009, Rancangan Bab 5): pengajuan dengan hitung
//! snapshot server, persetujuan berjenjang (migrasi 012), realisasi
//! jam aktual saat persetujuan final, dan peringatan batas
//! jam hari/minggu dari parameter. Lembur TIDAK dihapus (405).
//!
//! ATURAN LEMBUR (migrasi 024): mode perusahaan (parameter
//! lembur.mode: PERINTAH/PENGAJUAN/HIBRIDA), perintah lembur (SPL)
//! di handlers::perintah, realisasi & durasi dibayar
//! (min(realisasi, rencana) -> minimum -> pembulatan), batas jam
//! harian/mingguan yang kini MENOLAK pengajuan baru (sebelumnya
//! hanya peringatan), flag lembur_berlaku hari libur, dan batas
//! hari pengajuan. Batas jam PP 35/2021 Pasal 26 (4 jam/hari,
//! 18 jam/minggu) menurut pasal itu sendiri TIDAK berlaku untuk
//! lembur pada istirahat mingguan/hari libur resmi — penegakan di
//! sini hanya untuk jenis HARI_KERJA; lembur HARI_LIBUR diatur
//! pola segmen Kepmenaker (maks 10/11 jam sesuai pola).
use crate::auth::AuthUser;
use crate::error::{AppError, AppResult, ValidJson, ValidQuery};
use crate::handlers::nama_karyawan;
use crate::models::{LemburInput, LemburResponse, LemburSegmenItem, PengajuanStatusInput, RealisasiInput};
use crate::repositories::{JamKerjaRepository, KalenderRepository, KaryawanRepository, KomponenRepository, LemburRepository, PerintahLemburRepository, RosterRepository};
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
    // Peringatan batas hanya untuk baris HARI_KERJA yang masih
    // menunggu (batas Pasal 26 tidak berlaku untuk hari libur).
    let mut peringatan = None;
    if persetujuan::sedang_menunggu(&l.status) && l.jenis == "HARI_KERJA" {
        if let Ok(konteks) = svc_param::konteks_lembur(&st.db, &l.tanggal).await {
            let mut pesan: Vec<String> = Vec::new();
            if l.total_jam > konteks.maks_jam_hari {
                pesan.push(format!("jam lembur {} melebihi batas per hari ({} jam)", l.total_jam, konteks.maks_jam_hari));
            }
            if let Ok(tgl) = NaiveDate::parse_from_str(&l.tanggal, "%Y-%m-%d") {
                let senin = tgl - chrono::Duration::days(tgl.weekday().num_days_from_monday() as i64);
                let minggu = senin + chrono::Duration::days(6);
                if let Ok(total) = repo.total_jam_rentang_jenis(l.karyawan_id, &senin.format("%Y-%m-%d").to_string(), &minggu.format("%Y-%m-%d").to_string(), "HARI_KERJA", None).await {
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
        perintah_id: l.perintah_id,
        realisasi_mulai: l.realisasi_mulai, realisasi_selesai: l.realisasi_selesai,
        durasi_rencana_menit: l.durasi_rencana_menit,
        durasi_realisasi_menit: l.durasi_realisasi_menit,
        durasi_dibayar_menit: l.durasi_dibayar_menit,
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

/// Rentang minggu (Senin..Minggu) yang memuat tanggal itu.
fn rentang_minggu(tanggal: &str) -> AppResult<(String, String)> {
    let tgl = NaiveDate::parse_from_str(tanggal, "%Y-%m-%d")
        .map_err(|_| AppError::bad("tanggal tidak valid"))?;
    let senin = tgl - chrono::Duration::days(tgl.weekday().num_days_from_monday() as i64);
    let minggu = senin + chrono::Duration::days(6);
    Ok((senin.format("%Y-%m-%d").to_string(), minggu.format("%Y-%m-%d").to_string()))
}

/// Penegakan batas jam HARI_KERJA (migrasi 024): total durasi yang
/// akan dibayar (menunggu + disetujui) pada hari & minggu tanggal
/// itu ditambah durasi baru tidak boleh melewati parameter
/// lembur.maks_jam_hari / lembur.maks_jam_minggu. Pesan menyebut
/// batasnya. Dipakai pembuatan pengajuan DAN perintah lembur.
pub async fn cek_batas_jam(st: &AppState, karyawan_id: i32, tanggal: &str, durasi_baru_jam: f64, konteks: &svc_param::KonteksLembur) -> AppResult<()> {
    let repo = LemburRepository::new(st.db.clone());
    let total_hari = repo.total_jam_rentang_jenis(karyawan_id, tanggal, tanggal, "HARI_KERJA", None).await?;
    if total_hari + durasi_baru_jam > konteks.maks_jam_hari + 1e-9 {
        return Err(AppError::bad(format!(
            "total lembur hari kerja pada {tanggal} akan menjadi {:.2} jam, melebihi batas per hari ({} jam) yang ditetapkan perusahaan",
            total_hari + durasi_baru_jam, konteks.maks_jam_hari)));
    }
    let (senin, minggu) = rentang_minggu(tanggal)?;
    let total_minggu = repo.total_jam_rentang_jenis(karyawan_id, &senin, &minggu, "HARI_KERJA", None).await?;
    if total_minggu + durasi_baru_jam > konteks.maks_jam_minggu + 1e-9 {
        return Err(AppError::bad(format!(
            "total lembur hari kerja pada minggu {senin} s/d {minggu} akan menjadi {:.2} jam, melebihi batas per minggu ({} jam) yang ditetapkan perusahaan",
            total_minggu + durasi_baru_jam, konteks.maks_jam_minggu)));
    }
    Ok(())
}

/// Selesaikan perintah tertaut pengajuan menurut mode perusahaan
/// (migrasi 024). Mengembalikan id perintah yang disimpan:
/// - PERINTAH: wajib ada perintah AKTIF untuk karyawan & tanggal
///   itu (id dari klien divalidasi cocok; tanpa id, perintah aktif
///   pertama ditautkan otomatis). Tanpa perintah -> 400.
/// - HIBRIDA: opsional; bila id diberikan, divalidasi cocok.
/// - PENGAJUAN: perintah diabaikan (tidak ditautkan).
async fn selesaikan_perintah(st: &AppState, mode: &str, karyawan_id: i32, tanggal: &str, perintah_id: Option<i32>) -> AppResult<Option<i32>> {
    let repo = PerintahLemburRepository::new(st.db.clone());
    let validasi_cocok = |p: &crate::entities::perintah_lembur::Model| -> AppResult<()> {
        if p.karyawan_id != karyawan_id || p.tanggal != tanggal {
            return Err(AppError::bad("perintah lembur tidak cocok dengan karyawan/tanggal pengajuan ini"));
        }
        if p.status != "AKTIF" {
            return Err(AppError::bad(format!("perintah lembur sudah tidak aktif (status {})", p.status)));
        }
        Ok(())
    };
    match mode {
        "PERINTAH" => {
            if let Some(pid) = perintah_id {
                let p = repo.find_by_id(pid).await?
                    .ok_or_else(|| AppError::not_found("perintah lembur tidak ditemukan"))?;
                validasi_cocok(&p)?;
                return Ok(Some(pid));
            }
            let aktif = repo.find_aktif(karyawan_id, tanggal).await?;
            match aktif.first() {
                Some(p) => Ok(Some(p.id)),
                None => Err(AppError::bad(format!(
                    "tidak ada perintah lembur (SPL) aktif untuk karyawan ini pada {tanggal}; mode perusahaan saat ini PERINTAH — lembur hanya berlaku bila ada perintah dari atasan/HR"))),
            }
        }
        "HIBRIDA" => {
            if let Some(pid) = perintah_id {
                let p = repo.find_by_id(pid).await?
                    .ok_or_else(|| AppError::not_found("perintah lembur tidak ditemukan"))?;
                validasi_cocok(&p)?;
                return Ok(Some(pid));
            }
            Ok(None)
        }
        _ => Ok(None),
    }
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
    // Batas hari pengajuan (migrasi 024): tanggal yang sudah lewat
    // lebih dari N hari tidak dapat diajukan lagi (0 = tanpa batas).
    if konteks.batas_hari_pengajuan > 0 {
        let tgl = NaiveDate::parse_from_str(&body.tanggal, "%Y-%m-%d")
            .map_err(|_| AppError::bad("tanggal tidak valid"))?;
        let lewat = (Local::now().date_naive() - tgl).num_days();
        if lewat > konteks.batas_hari_pengajuan as i64 {
            return Err(AppError::bad(format!(
                "pengajuan lembur untuk {tgl} sudah lewat {lewat} hari, melebihi batas hari pengajuan perusahaan ({} hari)",
                konteks.batas_hari_pengajuan)));
        }
    }
    // Flag hari libur (migrasi 024): perusahaan dapat menetapkan
    // hari libur tertentu BUKAN hari lembur — ditolak di semua mode.
    if let Some(libur) = KalenderRepository::new(st.db.clone()).find_libur_tanggal(&body.tanggal).await? {
        if !libur.lembur_berlaku {
            return Err(AppError::bad(format!(
                "{} ({}) ditetapkan perusahaan sebagai hari libur yang bukan hari lembur; pengajuan lembur pada tanggal ini tidak berlaku",
                libur.nama, body.tanggal)));
        }
    }
    // Mode perusahaan & perintah tertaut (migrasi 024).
    let perintah_id = selesaikan_perintah(&st, &konteks.mode, k.id, &body.tanggal, body.perintah_id).await?;
    // Durasi: rencana, realisasi (bila diisi), dan yang DIBAYAR.
    let rencana_menit = svc::durasi_menit(&body.jam_mulai, &body.jam_selesai)
        .ok_or_else(|| AppError::bad("jam_mulai/jam_selesai tidak valid"))?;
    let realisasi_menit = match (&body.realisasi_mulai, &body.realisasi_selesai) {
        (Some(m), Some(s)) => Some(svc::durasi_menit(m, s)
            .ok_or_else(|| AppError::bad("realisasi_mulai/realisasi_selesai tidak valid"))?),
        _ => None,
    };
    let dibayar_menit = svc::durasi_dibayar_menit(rencana_menit, realisasi_menit, konteks.minimum_menit, konteks.pembulatan_menit);
    let total_jam = dibayar_menit as f64 / 60.0;
    // Batas jam hanya ditegakkan untuk HARI_KERJA (Pasal 26 tidak
    // berlaku untuk istirahat mingguan/hari libur resmi).
    if body.jenis == "HARI_KERJA" {
        cek_batas_jam(&st, k.id, &body.tanggal, total_jam, &konteks).await?;
    }
    let (tetap, total_upah) = komponen_upah(&st, k.id, k.gaji_pokok).await;
    let dasar = svc::dasar_upah_sebulan(k.gaji_pokok, tetap, total_upah, konteks.dasar_min_persen);
    let pola = pola_karyawan(&st, k.id, &body.tanggal).await;
    let hasil = svc::hitung_lembur(dasar, total_jam, &body.jenis, &pola, &konteks);
    let segmen: Vec<(f64, f64, i64)> = hasil.segmen.iter().map(|s| (s.pengali, s.jam, s.jumlah)).collect();
    let repo = LemburRepository::new(st.db.clone());
    let realisasi_pair = match (&body.realisasi_mulai, &body.realisasi_selesai) {
        (Some(m), Some(s)) => Some((m.as_str(), s.as_str())),
        _ => None,
    };
    let l = repo.create(
        k.id, &body.tanggal, &body.jam_mulai, &body.jam_selesai, &body.jenis,
        body.alasan.as_deref().unwrap_or(""), persetujuan::status_awal(k.atasan_id),
        hasil.total_jam, hasil.upah_sejam, hasil.dasar_upah, hasil.total_upah,
        Some(&pola), &segmen, &k.nama, &k.divisi, &sekarang(),
        perintah_id, realisasi_pair, (Some(rencana_menit), realisasi_menit, Some(dibayar_menit)),
    ).await?;
    Ok(Json(resp(&st, l).await))
}

/// PUT /lembur/:id/realisasi — isi/ubah jam realisasi pengajuan
/// yang masih MENUNGGU oleh pemilik pengajuan atau atasan
/// langsungnya (migrasi 024). Hitungan snapshot dihitung ulang
/// dari aturan durasi dibayar yang sama seperti pembuatan.
pub async fn update_realisasi(State(st): State<AppState>, user: AuthUser, Path(raw): Path<String>, ValidJson(body): ValidJson<RealisasiInput>) -> AppResult<Json<LemburResponse>> {
    let id = validasi::parse_id(&raw, "id lembur")?;
    validasi::validasi_realisasi(&body)?;
    let repo = LemburRepository::new(st.db.clone());
    let existing = repo.find_by_id(id).await?
        .ok_or_else(|| AppError::not_found("lembur tidak ditemukan"))?;
    if !persetujuan::sedang_menunggu(&existing.status) {
        return Err(AppError::bad("realisasi hanya dapat diisi selama pengajuan masih menunggu persetujuan"));
    }
    let k = KaryawanRepository::new(st.db.clone()).find_by_id(existing.karyawan_id).await?;
    let atasan_id = k.as_ref().and_then(|k| k.atasan_id);
    let pemilik = user.karyawan_id == Some(existing.karyawan_id);
    let atasan = atasan_id.is_some() && user.karyawan_id == atasan_id;
    if !pemilik && !atasan {
        return Err(AppError::Forbidden("hanya pemilik pengajuan atau atasan langsungnya yang boleh mengisi realisasi lembur".into()));
    }
    repo.update_realisasi(id, Some(&body.realisasi_mulai), Some(&body.realisasi_selesai), &sekarang()).await?;
    let existing = repo.find_by_id(id).await?
        .ok_or_else(|| AppError::not_found("lembur tidak ditemukan"))?;
    hitung_ulang_durasi(&st, &existing, None).await?;
    let l = repo.find_by_id(id).await?
        .ok_or_else(|| AppError::not_found("lembur tidak ditemukan"))?;
    Ok(Json(resp(&st, l).await))
}

/// Hitung ulang snapshot durasi & upah satu pengajuan dari
/// rencana/realisasi tersimpan + konteks parameter tanggal lembur.
/// `realisasi_jam_override`: jam realisasi (f64) dari penyetuju
/// final (pola lama PengajuanStatusInput.jam_realisasi) — bila ada,
/// ia menjadi durasi realisasi (menit) untuk hitungan ini.
/// total_jam/total_upah selalu mengikuti durasi DIBAYAR.
async fn hitung_ulang_durasi(st: &AppState, existing: &crate::entities::lembur::Model, realisasi_jam_override: Option<f64>) -> AppResult<()> {
    let repo = LemburRepository::new(st.db.clone());
    let konteks = svc_param::konteks_lembur(&st.db, &existing.tanggal).await?;
    let rencana_menit = existing.durasi_rencana_menit
        .or_else(|| svc::durasi_menit(&existing.jam_mulai, &existing.jam_selesai))
        .unwrap_or(0);
    let realisasi_menit = match realisasi_jam_override {
        Some(j) => Some((j * 60.0).round() as i32),
        None => existing.durasi_realisasi_menit.or_else(|| match (&existing.realisasi_mulai, &existing.realisasi_selesai) {
            (Some(m), Some(s)) => svc::durasi_menit(m, s),
            _ => None,
        }),
    };
    let dibayar_menit = svc::durasi_dibayar_menit(rencana_menit, realisasi_menit, konteks.minimum_menit, konteks.pembulatan_menit);
    let pola = existing.pola_snapshot.clone().unwrap_or_else(|| "5_HARI".to_string());
    let hasil = svc::hitung_lembur(existing.dasar_upah_snapshot, dibayar_menit as f64 / 60.0, &existing.jenis, &pola, &konteks);
    repo.update_hitung_durasi(existing.id, hasil.total_jam, hasil.upah_sejam, hasil.total_upah,
        (Some(rencana_menit), realisasi_menit, Some(dibayar_menit)), &sekarang()).await?;
    let segmen: Vec<(f64, f64, i64)> = hasil.segmen.iter().map(|s| (s.pengali, s.jam, s.jumlah)).collect();
    repo.ganti_segmen(existing.id, &segmen).await?;
    Ok(())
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
    // Realisasi: pada persetujuan FINAL hitungan selalu dihitung
    // ulang dari aturan durasi dibayar (migrasi 024): realisasi
    // tersimpan (jam aktual karyawan/atasan), atau jam_realisasi
    // yang dikonfirmasi penyetuju final (pola lama), dibatasi
    // rencana, lalu minimum & pembulatan parameter.
    if target == persetujuan::DISETUJUI {
        hitung_ulang_durasi(&st, &existing, body.jam_realisasi).await?;
    }
    let l = repo.update_status(id, target, &sekarang()).await?
        .ok_or_else(|| AppError::not_found("lembur tidak ditemukan"))?;
    // Perintah tertaut menjadi TERPAKAI begitu pengajuan mencapai
    // status akhir mana pun (Disetujui/Ditolak/Dibatalkan).
    if !persetujuan::sedang_menunggu(&l.status) {
        if let Some(pid) = l.perintah_id {
            let _ = PerintahLemburRepository::new(st.db.clone())
                .update_status(pid, "TERPAKAI", &sekarang()).await;
        }
    }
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
