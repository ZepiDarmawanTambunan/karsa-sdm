use crate::auth::AuthUser;
use crate::error::{AppError, AppResult, ValidJson, ValidQuery};
use crate::services::validasi;
use crate::models::{KinerjaInput, KinerjaResponse, RingkasanTim};
use crate::repositories::{KaryawanRepository, KinerjaRepository};
use crate::AppState;
use axum::{extract::State, Json};
use serde::Deserialize;
use std::collections::BTreeMap;

#[derive(Deserialize)]
pub struct ListQuery { pub periode: Option<String> }

fn wajib_hr_manajer(user: &AuthUser) -> AppResult<()> {
    if user.peran != "Admin HR" && user.peran != "Manajer" {
        return Err(AppError::Forbidden("hanya Admin HR atau Manajer yang boleh mengelola penilaian kinerja".into()));
    }
    Ok(())
}

pub async fn list(State(st): State<AppState>, user: AuthUser, ValidQuery(q): ValidQuery<ListQuery>) -> AppResult<Json<Vec<KinerjaResponse>>> {
    // Filter periode pada daftar harus format YYYY-MM yang sah.
    if let Some(p) = &q.periode { if !p.is_empty() { validasi::validasi_periode(p, "periode")?; } }
    let repo = KinerjaRepository::new(st.db.clone());
    let karyawan = KaryawanRepository::new(st.db.clone());
    let mut out = Vec::new();
    for k in repo.list(q.periode.as_deref()).await? {
        // Self-service: peran Karyawan hanya melihat penilaiannya sendiri.
        if user.peran == "Karyawan" && user.karyawan_id != Some(k.karyawan_id) { continue; }
        // Riwayat penilaian memakai SNAPSHOT (migrasi 002); fallback ke
        // master hanya untuk baris lama tanpa snapshot.
        let m = karyawan.find_by_id(k.karyawan_id).await?;
        let ambil = |snap: &Option<String>, f: fn(&crate::entities::karyawan::Model) -> String| -> String {
            match snap { Some(v) if !v.is_empty() => v.clone(), _ => m.as_ref().map(f).unwrap_or_default() }
        };
        out.push(KinerjaResponse {
            id: k.id, karyawan_id: k.karyawan_id,
            karyawan_nama: ambil(&k.nama_snapshot, |x| x.nama.clone()),
            divisi: ambil(&k.divisi_snapshot, |x| x.divisi.clone()),
            jabatan: ambil(&k.jabatan_snapshot, |x| x.jabatan.clone()),
            periode: k.periode, skor: k.skor, catatan: k.catatan,
        });
    }
    Ok(Json(out))
}
pub async fn create(State(st): State<AppState>, user: AuthUser, ValidJson(body): ValidJson<KinerjaInput>) -> AppResult<Json<KinerjaResponse>> {
    wajib_hr_manajer(&user)?;
    validasi::validasi_kinerja(&body)?;
    validasi::validasi_id(body.karyawan_id, "karyawan_id")?;
    let karyawan = KaryawanRepository::new(st.db.clone());
    let m = karyawan.find_by_id(body.karyawan_id).await?.ok_or_else(|| AppError::not_found("karyawan tidak ditemukan"))?;
    let repo = KinerjaRepository::new(st.db.clone());
    let k = repo.create(&body, &m.nama, &m.divisi, &m.jabatan).await?;
    Ok(Json(KinerjaResponse { id: k.id, karyawan_id: k.karyawan_id, karyawan_nama: m.nama, divisi: m.divisi, jabatan: m.jabatan, periode: k.periode, skor: k.skor, catatan: k.catatan }))
}
/// Ringkasan rata-rata skor per divisi (agregasi dihitung dari data Repository).
pub async fn ringkasan_tim(State(st): State<AppState>, user: AuthUser) -> AppResult<Json<Vec<RingkasanTim>>> {
    wajib_hr_manajer(&user)?;
    let repo = KinerjaRepository::new(st.db.clone());
    let karyawan = KaryawanRepository::new(st.db.clone());
    let mut agg: BTreeMap<String, (i64, i64)> = BTreeMap::new();
    for k in repo.list(None).await? {
        // Ringkasan tim mengelompokkan berdasar divisi SNAPSHOT penilaian
        // (konsisten dengan daftar riwayatnya), fallback master bila kosong.
        let divisi = match &k.divisi_snapshot {
            Some(d) if !d.is_empty() => Some(d.clone()),
            _ => karyawan.find_by_id(k.karyawan_id).await?.map(|m| m.divisi),
        };
        if let Some(divisi) = divisi {
            let e = agg.entry(divisi).or_insert((0, 0));
            e.0 += k.skor as i64; e.1 += 1;
        }
    }
    Ok(Json(agg.into_iter().map(|(divisi, (total, jumlah))| RingkasanTim {
        divisi, rata_rata: if jumlah > 0 { (total as f64 / jumlah as f64 * 100.0).round() / 100.0 } else { 0.0 }, jumlah,
    }).collect()))
}
