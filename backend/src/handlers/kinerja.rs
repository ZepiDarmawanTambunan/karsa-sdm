use crate::auth::AuthUser;
use crate::error::{require_non_empty, AppError, AppResult};
use crate::models::{KinerjaInput, KinerjaResponse, RingkasanTim};
use crate::repositories::{KaryawanRepository, KinerjaRepository};
use crate::AppState;
use axum::{extract::{Query, State}, Json};
use serde::Deserialize;
use std::collections::BTreeMap;

#[derive(Deserialize)]
pub struct ListQuery { pub periode: Option<String> }

pub async fn list(State(st): State<AppState>, _u: AuthUser, Query(q): Query<ListQuery>) -> AppResult<Json<Vec<KinerjaResponse>>> {
    let repo = KinerjaRepository::new(st.db.clone());
    let karyawan = KaryawanRepository::new(st.db.clone());
    let mut out = Vec::new();
    for k in repo.list(q.periode.as_deref()).await? {
        let (nama, divisi) = match karyawan.find_by_id(k.karyawan_id).await? {
            Some(m) => (m.nama, m.divisi), None => (String::new(), String::new()),
        };
        out.push(KinerjaResponse { id: k.id, karyawan_id: k.karyawan_id, karyawan_nama: nama, divisi, periode: k.periode, skor: k.skor, catatan: k.catatan });
    }
    Ok(Json(out))
}
pub async fn create(State(st): State<AppState>, _u: AuthUser, Json(body): Json<KinerjaInput>) -> AppResult<Json<KinerjaResponse>> {
    require_non_empty(&body.periode, "periode")?;
    if !(0..=100).contains(&body.skor) { return Err(AppError::bad("skor harus 0-100")); }
    let karyawan = KaryawanRepository::new(st.db.clone());
    let m = karyawan.find_by_id(body.karyawan_id).await?.ok_or_else(|| AppError::not_found("karyawan tidak ditemukan"))?;
    let repo = KinerjaRepository::new(st.db.clone());
    let k = repo.create(&body).await?;
    Ok(Json(KinerjaResponse { id: k.id, karyawan_id: k.karyawan_id, karyawan_nama: m.nama, divisi: m.divisi, periode: k.periode, skor: k.skor, catatan: k.catatan }))
}
/// Ringkasan rata-rata skor per divisi (agregasi dihitung dari data Repository).
pub async fn ringkasan_tim(State(st): State<AppState>, _u: AuthUser) -> AppResult<Json<Vec<RingkasanTim>>> {
    let repo = KinerjaRepository::new(st.db.clone());
    let karyawan = KaryawanRepository::new(st.db.clone());
    let mut agg: BTreeMap<String, (i64, i64)> = BTreeMap::new();
    for k in repo.list(None).await? {
        if let Some(m) = karyawan.find_by_id(k.karyawan_id).await? {
            let e = agg.entry(m.divisi).or_insert((0, 0));
            e.0 += k.skor as i64; e.1 += 1;
        }
    }
    Ok(Json(agg.into_iter().map(|(divisi, (total, jumlah))| RingkasanTim {
        divisi, rata_rata: if jumlah > 0 { (total as f64 / jumlah as f64 * 100.0).round() / 100.0 } else { 0.0 }, jumlah,
    }).collect()))
}
