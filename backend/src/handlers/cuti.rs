//! CUTI & IZIN — pengajuan memakai MASTER jenis cuti (migrasi 010)
//! dan persetujuan BERJENJANG (migrasi 012):
//! - jenis dipilih dari master (jenis_cuti_id); kolom jenis tetap
//!   disimpan sebagai teks snapshot nama master.
//! - jumlah hari dihitung server menurut satuan kuota jenis
//!   (hari kerja di luar libur terdaftar / hari kalender).
//! - jenis berkuota: saldo dicek saat pengajuan (termasuk hari yang
//!   sedang dipesan pengajuan menunggu lain) -> 400 bila kurang;
//!   konsumsi resmi (terpakai) terjadi saat persetujuan FINAL dan
//!   idempotent (flag saldo_dikonsumsi).
//! - alur status: MENUNGGU_ATASAN -> MENUNGGU_HR -> Disetujui;
//!   Ditolak/Dibatalkan dari tingkat mana pun oleh pihak berhak.
//! - aturan lama tetap: cuti sakit > 1 hari kalender wajib lampiran
//!   Surat Dokter/Bukti Lainnya sebelum PERSETUJUAN FINAL.
use crate::auth::AuthUser;
use crate::error::{AppError, AppResult, ValidJson, ValidQuery};
use crate::services::validasi;
use crate::handlers::nama_karyawan;
use crate::models::{CutiInput, CutiResponse, PengajuanStatusInput};
use crate::repositories::{CutiRepository, KalenderRepository, KaryawanRepository};
use crate::services::{kalender as svc_kalender, persetujuan};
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
        id: c.id, karyawan_id: c.karyawan_id, jenis: c.jenis.clone(), tanggal_mulai: c.tanggal_mulai.clone(),
        tanggal_selesai: c.tanggal_selesai.clone(), alasan: c.alasan.clone(), status: c.status.clone(),
        status_label: persetujuan::label_status(&c.status),
        jenis_cuti_id: c.jenis_cuti_id, jumlah_hari: c.jumlah_hari,
    }
}

pub async fn list(State(st): State<AppState>, user: AuthUser, ValidQuery(q): ValidQuery<ListQuery>) -> AppResult<Json<Vec<CutiResponse>>> {
    if let Some(s) = &q.status { if !s.is_empty() { validasi::validasi_status_cuti(s)?; } }
    let repo = CutiRepository::new(st.db.clone());
    let mut out = Vec::new();
    for c in repo.list(q.status.as_deref()).await? {
        // Self-service: peran Karyawan hanya melihat cutinya sendiri.
        if user.peran == "Karyawan" && user.karyawan_id != Some(c.karyawan_id) { continue; }
        out.push(resp(&st, c).await);
    }
    Ok(Json(out))
}

pub async fn create(State(st): State<AppState>, user: AuthUser, ValidJson(body): ValidJson<CutiInput>) -> AppResult<Json<CutiResponse>> {
    // Validator Service dulu (termasuk konsistensi rentang tanggal),
    // baru cek relasi karyawan (tidak ditemukan -> 404 NOT_FOUND).
    validasi::validasi_cuti(&body)?;
    validasi::validasi_id(body.karyawan_id, "karyawan_id")?;
    // Self-service: akun berperan Karyawan hanya boleh mengajukan
    // cuti untuk karyawan yang tertaut ke akunnya sendiri.
    if user.peran == "Karyawan" && user.karyawan_id != Some(body.karyawan_id) {
        return Err(AppError::Forbidden("akun Karyawan hanya dapat mengajukan cuti untuk dirinya sendiri".into()));
    }
    let k = KaryawanRepository::new(st.db.clone()).find_by_id(body.karyawan_id).await?
        .ok_or_else(|| AppError::not_found("karyawan tidak ditemukan"))?;
    // Karyawan Nonaktif tidak dapat mengajukan cuti baru (riwayat cuti
    // lamanya tetap tersimpan dan tampil).
    if k.status == "Nonaktif" {
        return Err(AppError::bad("karyawan berstatus Nonaktif tidak dapat mengajukan cuti baru; aktifkan kembali terlebih dahulu"));
    }
    // Master jenis cuti: dari id yang dikirim, atau dicocokkan dari
    // teks jenis (kompatibilitas klien lama). Tanpa padanan master,
    // pengajuan diperlakukan sebagai jenis bebas tanpa kuota.
    let kalender_repo = KalenderRepository::new(st.db.clone());
    let jenis_master = match body.jenis_cuti_id {
        Some(jid) => {
            validasi::validasi_id(jid, "jenis_cuti_id")?;
            let j = kalender_repo.find_jenis_by_id(jid).await?
                .ok_or_else(|| AppError::not_found("jenis cuti tidak ditemukan"))?;
            if !j.aktif {
                return Err(AppError::bad("jenis cuti itu sudah dinonaktifkan; pilih jenis lain"));
            }
            Some(j)
        }
        None => {
            let teks = body.jenis.trim().to_lowercase();
            let semua = kalender_repo.list_jenis(true).await?;
            // Urutan pencocokan: nama persis -> kode persis -> nama
            // master mengandung teks ("Sakit" -> "Cuti Sakit").
            semua.iter().find(|j| j.nama.eq_ignore_ascii_case(&teks)).cloned()
                .or_else(|| semua.iter().find(|j| j.kode.eq_ignore_ascii_case(&teks)).cloned())
                .or_else(|| semua.into_iter().find(|j| j.nama.to_lowercase().contains(&teks)))
        }
    };
    // Tegakkan khusus_gender master jenis cuti (migrasi 013):
    // jenis yang khusus satu gender (mis. Melahirkan khusus P,
    // Ayah khusus L) hanya dapat diajukan karyawan bergender itu.
    // Karyawan yang jenis kelaminnya belum diisi juga ditolak untuk
    // jenis khusus — datanya harus dilengkapi dulu oleh HR.
    if let Some(j) = &jenis_master {
        if let Some(g) = &j.khusus_gender {
            if k.jenis_kelamin.as_deref() != Some(g.as_str()) {
                return Err(AppError::bad(format!(
                    "jenis cuti {} khusus untuk karyawan bergender {}; lengkapi/cocokkan data jenis kelamin karyawan",
                    j.nama, g
                )));
            }
        }
    }
    let (jenis_teks, jenis_id, jumlah_hari) = match &jenis_master {
        Some(j) => {
            let tanggal_libur: Vec<String> = kalender_repo.list_libur(None, true).await?
                .iter().map(|h| h.tanggal.clone()).collect();
            let jumlah = svc_kalender::jumlah_hari_pengajuan(j, &body.tanggal_mulai, &body.tanggal_selesai, &tanggal_libur);
            if jumlah <= 0.0 {
                return Err(AppError::bad("rentang tanggal tidak memuat hari yang dapat dihitung untuk jenis cuti ini (semua hari libur/akhir pekan)"));
            }
            // Cek saldo untuk jenis berkuota (termasuk pesanan menunggu).
            let tahun = svc_kalender::tahun_dari(&body.tanggal_mulai);
            svc_kalender::cek_saldo_cukup(&st.db, k.id, j, tahun, jumlah, None).await?;
            (j.nama.clone(), Some(j.id), Some(jumlah))
        }
        None => (body.jenis.clone(), None, None),
    };
    let repo = CutiRepository::new(st.db.clone());
    let c = repo.create(
        body.karyawan_id, &jenis_teks, &body.tanggal_mulai, &body.tanggal_selesai,
        body.alasan.as_deref().unwrap_or(""), &k.nama, &k.divisi,
        persetujuan::status_awal(k.atasan_id), jenis_id, jumlah_hari,
    ).await?;
    Ok(Json(resp(&st, c).await))
}

/// Ubah status cuti mengikuti alur berjenjang. Klien mengirim AKSI
/// ("Disetujui"/"Ditolak"/"Dibatalkan"); status tersimpan dihitung
/// Service persetujuan. Yang berhak memproses:
/// - tingkat atasan: akun atasan tertaut, atau Admin HR/Manajer;
/// - tingkat HR: Admin HR/Manajer;
/// - pembatalan: pemilik pengajuan atau Admin HR/Manajer.
pub async fn update_status(State(st): State<AppState>, user: AuthUser, Path(raw): Path<String>, ValidJson(body): ValidJson<PengajuanStatusInput>) -> AppResult<Json<CutiResponse>> {
    let id = validasi::parse_id(&raw, "id cuti")?;
    validasi::validasi_aksi_pengajuan(&body.status)?;
    let repo = CutiRepository::new(st.db.clone());
    let existing = repo.find_by_id(id).await?
        .ok_or_else(|| AppError::not_found("cuti tidak ditemukan"))?;
    if !persetujuan::sedang_menunggu(&existing.status) {
        return Err(AppError::bad("pengajuan cuti ini sudah berstatus akhir dan tidak dapat diproses lagi"));
    }
    let k = KaryawanRepository::new(st.db.clone()).find_by_id(existing.karyawan_id).await?;
    let atasan_id = k.as_ref().and_then(|k| k.atasan_id);
    if body.status == "Dibatalkan" {
        if !persetujuan::boleh_batalkan(&user, existing.karyawan_id) {
            return Err(AppError::Forbidden("hanya pemilik pengajuan atau Admin HR/Manajer yang boleh membatalkan cuti".into()));
        }
    } else if !persetujuan::boleh_proses(&user, &existing.status, atasan_id) {
        return Err(AppError::Forbidden("anda tidak berhak memproses cuti pada tingkat persetujuan ini".into()));
    }
    let target = persetujuan::status_berikut(&existing.status, &body.status)
        .ok_or_else(|| AppError::bad("transisi status tidak sah"))?;
    if target == persetujuan::DISETUJUI {
        // Aturan lampiran cuti sakit (TETAP): jenis sakit dengan
        // durasi inklusif > 1 hari WAJIB punya lampiran aktif
        // (Surat Dokter / Bukti Lainnya) sebelum PERSETUJUAN FINAL.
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
        // Cek ulang saldo pada saat persetujuan final (saldo bisa
        // berubah sejak pengajuan dibuat).
        if let (Some(jid), Some(jumlah)) = (existing.jenis_cuti_id, existing.jumlah_hari) {
            if let Some(jenis) = KalenderRepository::new(st.db.clone()).find_jenis_by_id(jid).await? {
                let tahun = svc_kalender::tahun_dari(&existing.tanggal_mulai);
                svc_kalender::cek_saldo_cukup(&st.db, existing.karyawan_id, &jenis, tahun, jumlah, Some(id)).await?;
            }
        }
    }
    let c = repo.update_status(id, target).await?.ok_or_else(|| AppError::not_found("cuti tidak ditemukan"))?;
    if target == persetujuan::DISETUJUI {
        // Efek samping final: konsumsi saldo (idempotent).
        svc_kalender::konsumsi_saldo(&st.db, &c).await?;
    }
    crate::services::audit::catat(&crate::repositories::AuditRepository::new(st.db.clone()), Some(&user),
        "KEPUTUSAN", "cuti", Some(c.id),
        format!("Cuti #{} ({}) {} -> {} oleh {}", c.id, c.jenis, existing.status, c.status, user.nama)).await;
    Ok(Json(resp(&st, c).await))
}

fn csv_escape(s: &str) -> String {
    if s.contains(',') || s.contains('"') || s.contains('\n') { format!("\"{}\"", s.replace('"', "\"\"")) } else { s.to_string() }
}

/// Export CSV — rute ini didaftarkan SEBELUM /cuti/:id agar tidak bentrok.
pub async fn export(State(st): State<AppState>, _u: AuthUser) -> AppResult<impl IntoResponse> {
    let repo = CutiRepository::new(st.db.clone());
    let mut csv = String::from("id,karyawan_id,karyawan_nama,jenis,tanggal_mulai,tanggal_selesai,alasan,status,status_label,jumlah_hari\n");
    for c in repo.list(None).await? {
        let nama = nama_karyawan(&st, c.karyawan_id).await;
        csv.push_str(&format!("{},{},{},{},{},{},{},{},{},{}\n",
            c.id, c.karyawan_id, csv_escape(&nama), csv_escape(&c.jenis), c.tanggal_mulai, c.tanggal_selesai,
            csv_escape(&c.alasan), c.status, csv_escape(&persetujuan::label_status(&c.status)),
            c.jumlah_hari.map(|j| j.to_string()).unwrap_or_default()));
    }
    Ok((StatusCode::OK, [(header::CONTENT_TYPE, "text/csv; charset=utf-8")], csv))
}
