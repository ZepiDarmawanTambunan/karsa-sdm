use crate::auth::AuthUser;
use crate::error::{AppError, AppResult};
use crate::handlers::nama_karyawan;
use crate::models::{AbsensiResponse, KaryawanIdInput, RekapItem};
use crate::error::{ValidJson, ValidQuery};
use crate::repositories::{AbsensiRepository, JamKerjaRepository, KaryawanRepository, RosterRepository};
use crate::services::jadwal;
use crate::AppState;
use axum::{extract::State, Json};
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
    let r = repo.create_berjadwal(
        body.karyawan_id, &tanggal, Some(jam), None, status, 0.0, &k.nama, &k.divisi,
        Some((&berlaku.nama, &berlaku.jam_masuk, &berlaku.jam_keluar)), keterangan,
    ).await?;
    // Lokasi check-in (migrasi 013, OPSIONAL & tidak memblokir):
    // hanya diproses bila parameter kantor terisi. Tanpa koordinat
    // dari perangkat -> TANPA_LOKASI; check-in tetap berhasil.
    let lat_p = crate::services::parameter::nilai_teks(&st.db, "kantor.lat", &tanggal).await.ok().filter(|s| !s.trim().is_empty());
    let long_p = crate::services::parameter::nilai_teks(&st.db, "kantor.long", &tanggal).await.ok().filter(|s| !s.trim().is_empty());
    let radius_p = crate::services::parameter::nilai_teks(&st.db, "kantor.radius_meter", &tanggal).await.ok().filter(|s| !s.trim().is_empty());
    // Radius <= 0 berarti fitur lokasi MATI (bawaan parameter).
    let titik: Option<(f64, f64, f64)> = match (lat_p, long_p, radius_p) {
        (Some(a), Some(o), Some(r)) => match (a.parse::<f64>(), o.parse::<f64>(), r.parse::<f64>()) {
            (Ok(a), Ok(o), Ok(r)) if r > 0.0 => Some((a, o, r)),
            _ => None,
        },
        _ => None,
    };
    if let Some((klat, klong, radius)) = titik {
        let (jarak, penanda) = match (body.lat, body.long) {
            (Some(lat), Some(long)) => {
                let j = haversine_m(klat, klong, lat, long);
                (Some(j), if j <= radius { "DALAM_RADIUS" } else { "LUAR_RADIUS" })
            }
            _ => (None, "TANPA_LOKASI"),
        };
        if let Ok(Some(r2)) = repo.set_lokasi(r.id, body.lat, body.long, jarak, Some(penanda)).await {
            return Ok(Json(resp(&st, r2).await));
        }
    }
    Ok(Json(resp(&st, r).await))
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
