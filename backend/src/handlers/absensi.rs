use crate::auth::AuthUser;
use crate::error::{AppError, AppResult};
use crate::handlers::nama_karyawan;
use crate::models::{AbsensiResponse, KaryawanIdInput, RekapItem};
use crate::error::{ValidJson, ValidQuery};
use crate::repositories::{AbsensiRepository, JamKerjaRepository, KaryawanRepository, RosterRepository};
use crate::services::{jadwal, validasi};
use crate::AppState;
use axum::{
    body::Body,
    extract::{Multipart, Path, State},
    http::{header, StatusCode},
    response::Response,
    Json,
};
use chrono::{Datelike, Duration, Local};
use serde::Deserialize;


/// Respons absensi memakai SNAPSHOT nama/divisi yang tersimpan di baris
/// (migrasi 002); fallback ke data master hanya untuk baris sangat lama
/// yang snapshot-nya kosong. Snapshot JADWAL (migrasi 004) ikut dibaca
/// apa adanya dari baris: nama pola/shift + jam jadwal saat check-in.
async fn resp(st: &AppState, r: crate::entities::absensi::Model) -> AbsensiResponse {
    let nama = match &r.nama_snapshot { Some(n) if !n.is_empty() => n.clone(), _ => nama_karyawan(st, r.karyawan_id).await };
    let divisi = match &r.divisi_snapshot { Some(d) if !d.is_empty() => d.clone(), _ => KaryawanRepository::new(st.db.clone()).find_by_id(r.karyawan_id).await.ok().flatten().map(|k| k.divisi).unwrap_or_default() };
    AbsensiResponse {
        karyawan_nama: nama, divisi,
        id: r.id, karyawan_id: r.karyawan_id, tanggal: r.tanggal, jam_masuk: r.jam_masuk,
        jam_keluar: r.jam_keluar, status: r.status, lembur_jam: r.lembur_jam,
        jadwal_nama: r.jadwal_nama_snapshot, jadwal_masuk: r.jadwal_masuk_snapshot,
        jadwal_keluar: r.jadwal_keluar_snapshot, keterangan: r.keterangan,
        lokasi_lat: r.lokasi_lat, lokasi_long: r.lokasi_long,
        jarak_meter: r.jarak_meter, penanda_lokasi: r.penanda_lokasi,
        foto_masuk_url: r.foto_masuk.as_ref().map(|_| format!("/absensi/{}/foto/masuk", r.id)),
        foto_keluar_url: r.foto_keluar.as_ref().map(|_| format!("/absensi/{}/foto/keluar", r.id)),
    }
}

/// Jarak dua titik koordinat (meter) — rumus haversine.
fn haversine_m(lat1: f64, lon1: f64, lat2: f64, lon2: f64) -> f64 {
    let r = 6_371_000.0f64;
    let dlat = (lat2 - lat1).to_radians();
    let dlon = (lon2 - lon1).to_radians();
    let a = (dlat / 2.0).sin().powi(2)
        + lat1.to_radians().cos() * lat2.to_radians().cos() * (dlon / 2.0).sin().powi(2);
    2.0 * r * a.sqrt().asin()
}

fn pola_dari(m: crate::entities::jam_kerja::Model) -> jadwal::Pola {
    jadwal::Pola {
        nama: m.nama, jam_masuk: m.jam_masuk, jam_keluar: m.jam_keluar,
        lintas_hari: m.lintas_hari, toleransi_menit: m.toleransi_menit, hari_kerja: m.hari_kerja,
    }
}

/// Resolusi jadwal yang berlaku untuk (karyawan, tanggal):
/// roster shift hari itu mengalahkan pola TETAP; tanpa roster berlaku
/// pola TETAP aktif (atau bawaan terbangun 08:00-17:00 Senin-Jumat
/// bila pola tetap belum dibuat). Logika murninya di services::jadwal.
async fn resolusi_untuk(st: &AppState, karyawan_id: i32, tanggal: &str, tanggal_naive: chrono::NaiveDate) -> AppResult<jadwal::JadwalBerlaku> {
    let roster_repo = RosterRepository::new(st.db.clone());
    let pola_repo = JamKerjaRepository::new(st.db.clone());
    let roster_pola = match roster_repo.find_by_karyawan_tanggal(karyawan_id, tanggal).await? {
        Some(r) => pola_repo.find_by_id(r.jam_kerja_id).await?.map(pola_dari),
        None => None,
    };
    let tetap_pola = pola_repo.find_tetap_aktif().await?.map(pola_dari);
    Ok(jadwal::resolusi(roster_pola, tetap_pola, tanggal_naive))
}

#[derive(Deserialize)]
pub struct ListQuery { pub tanggal: Option<String>, pub karyawan_id: Option<i32> }

pub async fn list(State(st): State<AppState>, _u: AuthUser, ValidQuery(q): ValidQuery<ListQuery>) -> AppResult<Json<Vec<AbsensiResponse>>> {
    // Query tervalidasi: tanggal bila diisi harus tanggal kalender
    // sah YYYY-MM-DD (mis. 2026-13-40 → 400); karyawan_id positif.
    if let Some(t) = &q.tanggal { if !t.is_empty() { crate::services::validasi::validasi_tanggal(t, "tanggal")?; } }
    if let Some(kid) = q.karyawan_id { crate::services::validasi::validasi_id(kid, "karyawan_id")?; }
    let repo = AbsensiRepository::new(st.db.clone());
    let rows = repo.list(q.tanggal.as_deref(), q.karyawan_id).await?;
    let mut out = Vec::new();
    for r in rows { out.push(resp(&st, r).await); }
    Ok(Json(out))
}

pub async fn checkin(State(st): State<AppState>, _u: AuthUser, ValidJson(body): ValidJson<crate::models::CheckinInput>) -> AppResult<Json<AbsensiResponse>> {
    crate::services::validasi::validasi_id(body.karyawan_id, "karyawan_id")?;
    let karyawan = KaryawanRepository::new(st.db.clone());
    let k = karyawan.find_by_id(body.karyawan_id).await?.ok_or_else(|| AppError::not_found("karyawan tidak ditemukan"))?;
    // Karyawan Nonaktif tidak dapat check-in (riwayat lamanya tetap terbaca).
    if k.status == "Nonaktif" {
        return Err(AppError::bad("karyawan berstatus Nonaktif tidak dapat check-in; aktifkan kembali terlebih dahulu"));
    }
    let repo = AbsensiRepository::new(st.db.clone());
    let now = Local::now();
    let tanggal = now.format("%Y-%m-%d").to_string();
    let jam = now.format("%H:%M").to_string();
    if let Some(existing) = repo.find_by_karyawan_tanggal(body.karyawan_id, &tanggal).await? {
        return Ok(Json(resp(&st, existing).await));
    }
    // Status Terlambat dari JADWAL YANG BERLAKU (roster shift atau
    // pola TETAP + toleransinya) — bukan lagi hardcode 08:00. Jadwal
    // yang dipakai DISALIN sebagai snapshot ke baris absensi.
    let berlaku = resolusi_untuk(&st, body.karyawan_id, &tanggal, now.date_naive()).await?;
    let status = jadwal::status_checkin(&jam, &berlaku);
    let keterangan = if berlaku.di_luar_hari_kerja {
        Some("Di luar hari kerja (pola tetap)")
    } else { None };
    let r = repo.create_berjadwal_tol(
        body.karyawan_id, &tanggal, Some(jam), None, status, 0.0, &k.nama, &k.divisi,
        Some((&berlaku.nama, &berlaku.jam_masuk, &berlaku.jam_keluar)), Some(berlaku.toleransi_menit), keterangan,
    ).await?;
    let r = proses_lokasi(&st, &repo, r, body.lat, body.long, &tanggal).await;
    Ok(Json(resp(&st, r).await))
}

/// Proses snapshot lokasi (migrasi 013, OPSIONAL & tidak pernah
/// memblokir): hanya berjalan bila parameter kantor.lat/long/
/// radius_meter terisi dan radius > 0 (radius <= 0 = fitur MATI).
/// Dengan koordinat perangkat -> jarak haversine + penanda
/// DALAM_RADIUS/LUAR_RADIUS; tanpa koordinat -> TANPA_LOKASI.
/// Mengembalikan baris terbaru (baris asal bila fitur mati/gagal).
async fn proses_lokasi(st: &AppState, repo: &AbsensiRepository, r: crate::entities::absensi::Model, lat: Option<f64>, long: Option<f64>, tanggal: &str) -> crate::entities::absensi::Model {
    let lat_p = crate::services::parameter::nilai_teks(&st.db, "kantor.lat", tanggal).await.ok().filter(|s| !s.trim().is_empty());
    let long_p = crate::services::parameter::nilai_teks(&st.db, "kantor.long", tanggal).await.ok().filter(|s| !s.trim().is_empty());
    let radius_p = crate::services::parameter::nilai_teks(&st.db, "kantor.radius_meter", tanggal).await.ok().filter(|s| !s.trim().is_empty());
    let titik: Option<(f64, f64, f64)> = match (lat_p, long_p, radius_p) {
        (Some(a), Some(o), Some(r)) => match (a.parse::<f64>(), o.parse::<f64>(), r.parse::<f64>()) {
            (Ok(a), Ok(o), Ok(r)) if r > 0.0 => Some((a, o, r)),
            _ => None,
        },
        _ => None,
    };
    if let Some((klat, klong, radius)) = titik {
        let (jarak, penanda) = match (lat, long) {
            (Some(la), Some(lo)) => {
                let j = haversine_m(klat, klong, la, lo);
                (Some(j), if j <= radius { "DALAM_RADIUS" } else { "LUAR_RADIUS" })
            }
            _ => (None, "TANPA_LOKASI"),
        };
        if let Ok(Some(r2)) = repo.set_lokasi(r.id, lat, long, jarak, Some(penanda)).await {
            return r2;
        }
    }
    r
}

pub async fn checkout(State(st): State<AppState>, _u: AuthUser, ValidJson(body): ValidJson<KaryawanIdInput>) -> AppResult<Json<AbsensiResponse>> {
    crate::services::validasi::validasi_id(body.karyawan_id, "karyawan_id")?;
    // Karyawan harus ada → 404 (sebelumnya baris absensi yang tidak
    // ketemu sudah 404 juga; kini pesannya eksplisit soal karyawan).
    KaryawanRepository::new(st.db.clone()).find_by_id(body.karyawan_id).await?
        .ok_or_else(|| AppError::not_found("karyawan tidak ditemukan"))?;
    let repo = AbsensiRepository::new(st.db.clone());
    let now = Local::now();
    let tanggal = now.format("%Y-%m-%d").to_string();
    let jam = now.format("%H:%M").to_string();
    // Baris hari ini didahulukan. Bila tidak ada, cari baris KEMARIN
    // yang belum check-out dan jadwal snapshot-nya lintas tengah
    // malam (shift malam): check-out pagi ini menutup baris kemarin.
    let mut berikutnya = false;
    let existing = match repo.find_by_karyawan_tanggal(body.karyawan_id, &tanggal).await? {
        Some(r) => Some(r),
        None => {
            let kemarin = (now.date_naive() - Duration::days(1)).format("%Y-%m-%d").to_string();
            match repo.find_by_karyawan_tanggal(body.karyawan_id, &kemarin).await? {
                Some(r) if r.jam_keluar.is_none() && jadwal_lintas(&r) => { berikutnya = true; Some(r) }
                _ => None,
            }
        }
    };
    let existing = existing.ok_or_else(|| AppError::not_found("absensi tidak ditemukan; lakukan check-in dulu"))?;
    // Lembur dihitung dari SNAPSHOT jadwal baris ini (bukan pola yang
    // mungkin sudah berubah): menit setelah jam keluar jadwal.
    let masuk_snap = existing.jadwal_masuk_snapshot.clone().unwrap_or_else(|| "08:00".to_string());
    let keluar_snap = existing.jadwal_keluar_snapshot.clone().unwrap_or_else(|| "17:00".to_string());
    let lintas = jadwal::menit(&keluar_snap) <= jadwal::menit(&masuk_snap);
    let lembur = jadwal::hitung_lembur_jam(&masuk_snap, &keluar_snap, lintas, &jam, berikutnya);
    let r = repo.checkout(existing.id, &jam, lembur).await?
        .ok_or_else(|| AppError::not_found("absensi tidak ditemukan; lakukan check-in dulu"))?;
    Ok(Json(resp(&st, r).await))
}

/// Jadwal snapshot baris ini lintas tengah malam? (jam keluar jadwal
/// tidak lebih besar dari jam masuk jadwal, mis. 23:00 -> 07:00.)
fn jadwal_lintas(r: &crate::entities::absensi::Model) -> bool {
    match (&r.jadwal_masuk_snapshot, &r.jadwal_keluar_snapshot) {
        (Some(m), Some(k)) => jadwal::menit(k) <= jadwal::menit(m),
        _ => false,
    }
}

// ---------- Absensi ONLINE: foto + GPS (migrasi 023) ----------
//
// Endpoint SELF-SERVICE: POST /absensi/masuk-online dan
// POST /absensi/keluar-online (multipart: foto [wajib, kecuali
// parameter absensi.foto_wajib dimatikan Admin HR], lat & long
// [opsional]). Endpoint ini TIDAK menerima karyawan_id — baris
// selalu milik karyawan yang tertaut ke akun pemanggil, dan hanya
// peran Karyawan yang boleh memakainya. Admin HR/Manajer tetap
// memakai pencatatan manual (/absensi/checkin & /checkout) untuk
// keadaan darurat. Foto disimpan di folder unggahan dengan nama
// UUID di subfolder "absensi/" dan path-nya dicatat di baris
// absensi (foto_masuk/foto_keluar) — BUKAN tabel dokumen, jadi
// tidak tampil di Arsip Dokumen. Pengambilan foto lewat
// GET /absensi/:id/foto/masuk|keluar dengan otorisasi.

/// Batas total body multipart absensi online (selaras dokumen).
const MAKS_TOTAL_BODY_ONLINE: usize = 25 * 1024 * 1024;

/// Petakan galat multipart ke format error tunggal (selaras
/// handlers::dokumen): 413 bawaan -> PayloadTooLarge; sisanya 400.
fn petakan_multipart_online(e: axum::extract::multipart::MultipartError) -> AppError {
    eprintln!("[karsa-api] multipart absensi online ditolak: {e}");
    if e.status() == StatusCode::PAYLOAD_TOO_LARGE {
        AppError::PayloadTooLarge("ukuran berkas melebihi batas maksimal 5 MB".into())
    } else {
        AppError::bad("isi multipart tidak valid: kirim field berkas 'foto' dan field teks 'lat'/'long' bila ada")
    }
}

/// Karyawan pemilik absensi online = karyawan yang tertaut ke akun
/// pemanggil. Hanya peran Karyawan; akun tanpa tautan -> 403.
fn karyawan_pemanggil(user: &AuthUser) -> AppResult<i32> {
    if user.peran != "Karyawan" {
        return Err(AppError::Forbidden("absensi online hanya untuk akun Karyawan; Admin HR/Manajer memakai pencatatan manual".into()));
    }
    user.karyawan_id.ok_or_else(|| AppError::Forbidden("akun Anda tidak tertaut ke data karyawan; hubungi Admin HR".into()))
}

/// Apakah foto wajib untuk absensi online hari ini (parameter
/// absensi.foto_wajib, bawaan 1 = wajib). Parameter tak terbaca
/// -> dianggap wajib (pilihan aman).
async fn foto_wajib(st: &AppState, tanggal: &str) -> bool {
    crate::services::parameter::nilai_f64(&st.db, "absensi.foto_wajib", tanggal).await
        .map(|v| v >= 0.5).unwrap_or(true)
}

struct MasukanOnline {
    foto: Option<Vec<u8>>,
    lat: Option<f64>,
    long: Option<f64>,
}

/// Baca multipart absensi online secara STREAMING per chunk:
/// field berkas "foto" (berhenti dibaca > 5 MB -> 413) dan field
/// teks "lat"/"long" (harus angka dalam rentang koordinat sah).
async fn baca_multipart_online(mut multipart: Multipart) -> AppResult<MasukanOnline> {
    let mut foto: Option<Vec<u8>> = None;
    let mut lat: Option<f64> = None;
    let mut long: Option<f64> = None;
    let mut total: usize = 0;
    while let Some(mut field) = multipart.next_field().await.map_err(petakan_multipart_online)? {
        let nama = field.name().unwrap_or("").to_string();
        let mut isi: Vec<u8> = Vec::new();
        while let Some(chunk) = field.chunk().await.map_err(petakan_multipart_online)? {
            total += chunk.len();
            if total > MAKS_TOTAL_BODY_ONLINE {
                return Err(AppError::PayloadTooLarge("ukuran total unggahan melebihi batas maksimal 25 MB".into()));
            }
            if nama == "foto" {
                if isi.len() + chunk.len() > validasi::MAKS_UKURAN_DOKUMEN {
                    return Err(AppError::PayloadTooLarge("ukuran foto melebihi batas maksimal 5 MB".into()));
                }
                isi.extend_from_slice(&chunk);
            } else if nama == "lat" || nama == "long" {
                isi.extend_from_slice(&chunk);
            }
            // Field lain (termasuk karyawan_id kiriman klien):
            // dihitung ke total, isinya SENGAJA diabaikan — absensi
            // online selalu untuk pemanggil sendiri.
        }
        match nama.as_str() {
            "foto" => foto = Some(isi),
            "lat" | "long" => {
                let teks = String::from_utf8(isi)
                    .map_err(|_| AppError::bad(format!("field '{nama}' harus berupa angka")))?;
                let teks = teks.trim();
                if !teks.is_empty() {
                    let v: f64 = teks.parse()
                        .map_err(|_| AppError::bad(format!("field '{nama}' harus berupa angka")))?;
                    let (min, maks) = if nama == "lat" { (-90.0, 90.0) } else { (-180.0, 180.0) };
                    if !v.is_finite() || v < min || v > maks {
                        return Err(AppError::bad(format!("field '{nama}' di luar rentang koordinat yang sah")));
                    }
                    if nama == "lat" { lat = Some(v) } else { long = Some(v) }
                }
            }
            _ => {}
        }
    }
    if let Some(f) = &foto {
        if f.is_empty() { return Err(AppError::bad("berkas foto tidak boleh kosong")); }
    }
    Ok(MasukanOnline { foto, lat, long })
}

/// Validasi foto absensi dari MAGIC BYTES: hanya JPEG/PNG asli.
/// Mengembalikan ekstensi kanonik ("jpg"/"png") atau 415.
fn validasi_foto(bytes: &[u8]) -> AppResult<&'static str> {
    match validasi::deteksi_tipe(bytes) {
        Some(("image/jpeg", ext)) => Ok(ext),
        Some(("image/png", ext)) => Ok(ext),
        _ => Err(AppError::UnsupportedMediaType("foto harus berupa gambar JPEG atau PNG asli dari kamera".into())),
    }
}

/// Simpan foto absensi ke folder unggahan (subfolder "absensi/",
/// nama UUID + ekstensi dari magic bytes). Mengembalikan path
/// relatif yang dicatat di baris absensi.
async fn simpan_foto(st: &AppState, bytes: &[u8]) -> AppResult<String> {
    let ekstensi = validasi_foto(bytes)?;
    let relatif = format!("absensi/{}.{}", uuid::Uuid::new_v4(), ekstensi);
    let tujuan = std::path::Path::new(&st.upload_dir).join(&relatif);
    if let Some(induk) = tujuan.parent() {
        tokio::fs::create_dir_all(induk).await
            .map_err(|e| AppError::Internal(format!("folder unggahan absensi tidak dapat dibuat: {e}")))?;
    }
    tokio::fs::write(&tujuan, bytes).await
        .map_err(|e| AppError::Internal(format!("foto absensi gagal disimpan: {e}")))?;
    Ok(relatif)
}

/// Persiapan bersama masuk/keluar online: peran & tautan akun,
/// karyawan pemanggil (404/Nonaktif), dan aturan foto wajib.
async fn siapkan_online(st: &AppState, user: &AuthUser, masukan: &MasukanOnline, tanggal: &str) -> AppResult<crate::entities::karyawan::Model> {
    let karyawan_id = karyawan_pemanggil(user)?;
    let k = KaryawanRepository::new(st.db.clone()).find_by_id(karyawan_id).await?
        .ok_or_else(|| AppError::not_found("karyawan tidak ditemukan"))?;
    if k.status == "Nonaktif" {
        return Err(AppError::bad("karyawan berstatus Nonaktif tidak dapat absen; hubungi Admin HR"));
    }
    if foto_wajib(st, tanggal).await && masukan.foto.is_none() {
        return Err(AppError::bad("foto wajib dilampirkan untuk absensi online; aktifkan kamera perangkat Anda"));
    }
    if let Some(f) = &masukan.foto { validasi_foto(f)?; }
    Ok(k)
}

pub async fn masuk_online(State(st): State<AppState>, user: AuthUser, multipart: Multipart) -> AppResult<Json<AbsensiResponse>> {
    let masukan = baca_multipart_online(multipart).await?;
    let now = Local::now();
    let tanggal = now.format("%Y-%m-%d").to_string();
    let jam = now.format("%H:%M").to_string();
    let k = siapkan_online(&st, &user, &masukan, &tanggal).await?;
    let repo = AbsensiRepository::new(st.db.clone());
    // Satu hari satu baris: baris dengan jam masuk terisi = duplikat
    // -> 409 CONFLICT (beda dengan check-in manual yang idempoten
    // mengembalikan baris lama; absensi online adalah bukti
    // kehadiran berkamera sehingga pengiriman ulang ditolak tegas).
    let berlaku = resolusi_untuk(&st, k.id, &tanggal, now.date_naive()).await?;
    let status = jadwal::status_checkin(&jam, &berlaku);
    let keterangan = if berlaku.di_luar_hari_kerja {
        Some("Di luar hari kerja (pola tetap)")
    } else { None };
    let r = match repo.find_by_karyawan_tanggal(k.id, &tanggal).await? {
        Some(existing) if existing.jam_masuk.is_some() => {
            return Err(AppError::conflict(format!(
                "Anda sudah absen masuk hari ini ({}); absen masuk ganda tidak dicatat",
                existing.jam_masuk.clone().unwrap_or_default())));
        }
        Some(existing) if existing.status == "Izin" || existing.status == "Dinas" => {
            return Err(AppError::conflict(format!(
                "hari ini sudah tercatat {}; absen masuk online tidak dapat dicatat", existing.status)));
        }
        Some(existing) => {
            // Baris kosong (mis. "Alpa" bawaan seed): isi baris itu,
            // jangan buat baris kedua untuk hari yang sama.
            let jadwal_opt = if existing.jadwal_nama_snapshot.is_none() {
                Some((berlaku.nama.as_str(), berlaku.jam_masuk.as_str(), berlaku.jam_keluar.as_str()))
            } else { None };
            repo.isi_masuk_tol(existing.id, &jam, status, jadwal_opt, Some(berlaku.toleransi_menit), keterangan).await?
                .ok_or_else(|| AppError::not_found("absensi tidak ditemukan"))?
        }
        None => repo.create_berjadwal_tol(
            k.id, &tanggal, Some(jam), None, status, 0.0, &k.nama, &k.divisi,
            Some((&berlaku.nama, &berlaku.jam_masuk, &berlaku.jam_keluar)), Some(berlaku.toleransi_menit), keterangan,
        ).await?,
    };
    let r = match &masukan.foto {
        Some(bytes) => {
            let path = simpan_foto(&st, bytes).await?;
            repo.set_foto_masuk(r.id, &path).await?.unwrap_or(r)
        }
        None => r,
    };
    let r = proses_lokasi(&st, &repo, r, masukan.lat, masukan.long, &tanggal).await;
    Ok(Json(resp(&st, r).await))
}

pub async fn keluar_online(State(st): State<AppState>, user: AuthUser, multipart: Multipart) -> AppResult<Json<AbsensiResponse>> {
    let masukan = baca_multipart_online(multipart).await?;
    let now = Local::now();
    let tanggal = now.format("%Y-%m-%d").to_string();
    let jam = now.format("%H:%M").to_string();
    let k = siapkan_online(&st, &user, &masukan, &tanggal).await?;
    let repo = AbsensiRepository::new(st.db.clone());
    // Baris hari ini yang sudah masuk & belum keluar didahulukan.
    // Bila belum ada, baris KEMARIN yang belum keluar dan jadwalnya
    // lintas tengah malam ditutup pagi ini (selaras check-out
    // manual). Sudah keluar -> 409; belum masuk sama sekali -> 404.
    let mut berikutnya = false;
    let existing = match repo.find_by_karyawan_tanggal(k.id, &tanggal).await? {
        Some(r) if r.jam_keluar.is_some() => {
            return Err(AppError::conflict("Anda sudah absen keluar hari ini; absen keluar ganda tidak dicatat"));
        }
        Some(r) if r.jam_masuk.is_some() => Some(r),
        _ => {
            let kemarin = (now.date_naive() - Duration::days(1)).format("%Y-%m-%d").to_string();
            match repo.find_by_karyawan_tanggal(k.id, &kemarin).await? {
                Some(r) if r.jam_masuk.is_some() && r.jam_keluar.is_none() && jadwal_lintas(&r) => { berikutnya = true; Some(r) }
                _ => None,
            }
        }
    };
    let existing = existing.ok_or_else(|| AppError::not_found("belum ada absen masuk hari ini; lakukan absen masuk dulu"))?;
    // Jam pulang tidak boleh lebih awal dari jam masuk (baris hari
    // yang sama; baris lintas malam memang menyeberang tanggal).
    if !berikutnya {
        if let Some(jm) = &existing.jam_masuk {
            if jam < *jm {
                return Err(AppError::bad("jam absen keluar tidak boleh lebih awal dari jam absen masuk"));
            }
        }
    }
    // Lembur dihitung dari SNAPSHOT jadwal baris ini (selaras
    // check-out manual).
    let masuk_snap = existing.jadwal_masuk_snapshot.clone().unwrap_or_else(|| "08:00".to_string());
    let keluar_snap = existing.jadwal_keluar_snapshot.clone().unwrap_or_else(|| "17:00".to_string());
    let lintas = jadwal::menit(&keluar_snap) <= jadwal::menit(&masuk_snap);
    let lembur = jadwal::hitung_lembur_jam(&masuk_snap, &keluar_snap, lintas, &jam, berikutnya);
    let r = repo.checkout(existing.id, &jam, lembur).await?
        .ok_or_else(|| AppError::not_found("absensi tidak ditemukan; lakukan absen masuk dulu"))?;
    let r = match &masukan.foto {
        Some(bytes) => {
            let path = simpan_foto(&st, bytes).await?;
            repo.set_foto_keluar(r.id, &path).await?.unwrap_or(r)
        }
        None => r,
    };
    // Lokasi absen keluar hanya mengisi snapshot lokasi bila baris
    // belum punya penanda (snapshot utama tetap milik absen masuk).
    let r = if r.penanda_lokasi.is_none() {
        proses_lokasi(&st, &repo, r, masukan.lat, masukan.long, &tanggal).await
    } else { r };
    Ok(Json(resp(&st, r).await))
}

/// Ambil berkas foto absensi: GET /absensi/:id/foto/masuk|keluar.
/// Boleh: pemilik sendiri, atasan langsungnya, Admin HR, Manajer.
/// Karyawan lain -> 403. Path fisik tidak pernah terekspos: yang
/// dipakai adalah path relatif yang tercatat di baris absensi.
pub async fn foto(State(st): State<AppState>, user: AuthUser, Path((raw_id, jenis)): Path<(String, String)>) -> AppResult<Response> {
    let id = validasi::parse_id(&raw_id, "id absensi")?;
    if jenis != "masuk" && jenis != "keluar" {
        return Err(AppError::bad("jenis foto tidak valid; gunakan 'masuk' atau 'keluar'"));
    }
    let repo = AbsensiRepository::new(st.db.clone());
    let row = repo.find_by_id(id).await?
        .ok_or_else(|| AppError::not_found("absensi tidak ditemukan"))?;
    let relatif = if jenis == "masuk" { row.foto_masuk.clone() } else { row.foto_keluar.clone() }
        .ok_or_else(|| AppError::not_found("foto absensi tidak ditemukan"))?;
    let boleh = user.peran == "Admin HR" || user.peran == "Manajer"
        || user.karyawan_id == Some(row.karyawan_id)
        || match KaryawanRepository::new(st.db.clone()).find_by_id(row.karyawan_id).await? {
            Some(k) => k.atasan_id.is_some() && k.atasan_id == user.karyawan_id,
            None => false,
        };
    if !boleh {
        return Err(AppError::Forbidden("Anda tidak berhak melihat foto absensi ini".into()));
    }
    let path = std::path::Path::new(&st.upload_dir).join(&relatif);
    let bytes = tokio::fs::read(&path).await
        .map_err(|e| AppError::Internal(format!("berkas foto absensi hilang di disk: {e}")))?;
    let mime = if relatif.ends_with(".png") { "image/png" } else { "image/jpeg" };
    Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, mime)
        .header(header::CONTENT_DISPOSITION, format!("inline; filename=\"foto-absensi-{id}-{jenis}\""))
        .body(Body::from(bytes))
        .map_err(|e| AppError::Internal(format!("respons foto gagal dibangun: {e}")))
}

// ---------- Rekap Absensi Periode (migrasi 024) ----------
//
// GET /absensi/rekap-periode?dari&sampai: agregasi per karyawan
// aktif (hadir/terlambat + total menit & rincian tanggalnya/alpa
// + tanggalnya/izin/dinas) untuk rentang tanggal pilihan — beda
// dari /absensi/rekap mingguan di bawah yang perilakunya tetap.
// Admin HR & Manajer melihat semua; peran Karyawan hanya baris
// miliknya sendiri. Ekspor CSV di /absensi/rekap-periode/ekspor.

#[derive(Deserialize)]
pub struct RekapPeriodeQuery { pub dari: Option<String>, pub sampai: Option<String> }

fn validasi_rentang_rekap(q: &RekapPeriodeQuery) -> AppResult<(String, String)> {
    let dari = q.dari.as_deref().filter(|s| !s.is_empty())
        .ok_or_else(|| AppError::bad("parameter 'dari' (YYYY-MM-DD) wajib diisi"))?;
    let sampai = q.sampai.as_deref().filter(|s| !s.is_empty())
        .ok_or_else(|| AppError::bad("parameter 'sampai' (YYYY-MM-DD) wajib diisi"))?;
    let d = validasi::validasi_tanggal(dari, "dari")?;
    let s = validasi::validasi_tanggal(sampai, "sampai")?;
    if s < d {
        return Err(AppError::bad("tanggal 'sampai' tidak boleh lebih awal dari tanggal 'dari'"));
    }
    if (s - d).num_days() > 365 {
        return Err(AppError::bad("rentang rekap terlalu panjang: maksimal 366 hari"));
    }
    Ok((dari.to_string(), sampai.to_string()))
}

async fn susun_rekap_periode(st: &AppState, user: &AuthUser, dari: &str, sampai: &str) -> AppResult<Vec<crate::models::RekapPeriodeItem>> {
    let repo = AbsensiRepository::new(st.db.clone());
    let mut rows = repo.list_between(dari, sampai).await?;
    let krepo = KaryawanRepository::new(st.db.clone());
    let mut master = std::collections::HashMap::new();
    for k in krepo.list(None, None, None).await? {
        master.insert(k.id, crate::services::rekap_absensi::KaryawanRingkas {
            nama: k.nama.clone(), divisi: k.divisi.clone(),
            aktif: k.status != "Nonaktif",
        });
    }
    if user.peran == "Karyawan" {
        // Self-service: hanya baris milik akun sendiri, apa adanya.
        let own = user.karyawan_id.unwrap_or(-1);
        rows.retain(|r| r.karyawan_id == own);
        return Ok(crate::services::rekap_absensi::susun(&rows, &master, false));
    }
    Ok(crate::services::rekap_absensi::susun(&rows, &master, true))
}

pub async fn rekap_periode(State(st): State<AppState>, user: AuthUser, ValidQuery(q): ValidQuery<RekapPeriodeQuery>) -> AppResult<Json<Vec<crate::models::RekapPeriodeItem>>> {
    let (dari, sampai) = validasi_rentang_rekap(&q)?;
    Ok(Json(susun_rekap_periode(&st, &user, &dari, &sampai).await?))
}

fn csv_escape_rekap(s: &str) -> String {
    if s.contains(',') || s.contains('"') || s.contains('\n') || s.contains(';') {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}

pub async fn rekap_periode_ekspor(State(st): State<AppState>, user: AuthUser, ValidQuery(q): ValidQuery<RekapPeriodeQuery>) -> AppResult<impl axum::response::IntoResponse> {
    let (dari, sampai) = validasi_rentang_rekap(&q)?;
    let items = susun_rekap_periode(&st, &user, &dari, &sampai).await?;
    let mut csv = String::from("karyawan_id,nama,divisi,jumlah_hadir,jumlah_terlambat,total_menit_terlambat,tanggal_terlambat,jumlah_alpa,tanggal_alpa,jumlah_izin,jumlah_dinas,jumlah_hari_tercatat\n");
    for it in &items {
        let rincian = it.terlambat_rincian.iter()
            .map(|r| format!("{} ({} menit)", r.tanggal, r.menit))
            .collect::<Vec<_>>().join("; ");
        csv.push_str(&format!("{},{},{},{},{},{},{},{},{},{},{},{}\n",
            it.karyawan_id, csv_escape_rekap(&it.nama), csv_escape_rekap(&it.divisi),
            it.jumlah_hadir, it.jumlah_terlambat, it.total_menit_terlambat,
            csv_escape_rekap(&rincian), it.jumlah_alpa,
            csv_escape_rekap(&it.tanggal_alpa.join("; ")),
            it.jumlah_izin, it.jumlah_dinas, it.jumlah_hari_tercatat));
    }
    Ok((StatusCode::OK, [(header::CONTENT_TYPE, "text/csv; charset=utf-8")], csv))
}

/// Ringkasan per status untuk minggu berjalan (Senin s/d hari ini).
pub async fn rekap(State(st): State<AppState>, _u: AuthUser) -> AppResult<Json<Vec<RekapItem>>> {
    let repo = AbsensiRepository::new(st.db.clone());
    let today = Local::now().date_naive();
    let senin = today - Duration::days(today.weekday().num_days_from_monday() as i64);
    let rows = repo.list_between(&senin.format("%Y-%m-%d").to_string(), &today.format("%Y-%m-%d").to_string()).await?;
    let mut out: Vec<RekapItem> = ["Hadir", "Terlambat", "Izin", "Alpa", "Dinas"].iter()
        .map(|s| RekapItem { status: s.to_string(), jumlah: rows.iter().filter(|r| r.status == *s).count() as i64 }).collect();
    out.retain(|_| true);
    Ok(Json(out))
}
