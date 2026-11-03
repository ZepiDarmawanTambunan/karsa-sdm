use crate::auth::AuthUser;
use crate::error::{require_email, require_non_empty, AppError, AppResult};
use crate::models::{KaryawanInput, KaryawanResponse};
use crate::repositories::KaryawanRepository;
use crate::AppState;
use axum::{extract::{Path, Query, State}, Json};
use serde::Deserialize;

#[derive(Deserialize)]
pub struct ListQuery { pub search: Option<String>, pub divisi: Option<String>, pub status: Option<String> }

fn validasi(i: &KaryawanInput) -> AppResult<()> {
    require_non_empty(&i.nama, "nama")?;
    require_email(&i.email)?;
    require_non_empty(&i.divisi, "divisi")?;
    require_non_empty(&i.jabatan, "jabatan")?;
    require_non_empty(&i.tanggal_masuk, "tanggal_masuk")?;
    if i.gaji_pokok < 0 { return Err(AppError::bad("gaji_pokok tidak boleh negatif")); }
    Ok(())
}

pub async fn list(State(st): State<AppState>, _u: AuthUser, Query(q): Query<ListQuery>) -> AppResult<Json<Vec<KaryawanResponse>>> {
    let repo = KaryawanRepository::new(st.db.clone());
    Ok(Json(repo.list(q.search.as_deref(), q.divisi.as_deref(), q.status.as_deref()).await?))
}
pub async fn get_one(State(st): State<AppState>, _u: AuthUser, Path(id): Path<i32>) -> AppResult<Json<KaryawanResponse>> {
    let repo = KaryawanRepository::new(st.db.clone());
    repo.find_by_id(id).await?.map(Json).ok_or_else(|| AppError::not_found("karyawan tidak ditemukan"))
}
pub async fn create(State(st): State<AppState>, _u: AuthUser, Json(body): Json<KaryawanInput>) -> AppResult<Json<KaryawanResponse>> {
    validasi(&body)?;
    let repo = KaryawanRepository::new(st.db.clone());
    Ok(Json(repo.create(&body).await?))
}
pub async fn update(State(st): State<AppState>, _u: AuthUser, Path(id): Path<i32>, Json(body): Json<KaryawanInput>) -> AppResult<Json<KaryawanResponse>> {
    validasi(&body)?;
    let repo = KaryawanRepository::new(st.db.clone());
    repo.update(id, &body).await?.map(Json).ok_or_else(|| AppError::not_found("karyawan tidak ditemukan"))
}
pub async fn remove(State(st): State<AppState>, _u: AuthUser, Path(id): Path<i32>) -> AppResult<Json<serde_json::Value>> {
    let repo = KaryawanRepository::new(st.db.clone());
    if repo.delete(id).await? { Ok(Json(serde_json::json!({ "deleted": true, "id": id }))) }
    else { Err(AppError::not_found("karyawan tidak ditemukan")) }
}
