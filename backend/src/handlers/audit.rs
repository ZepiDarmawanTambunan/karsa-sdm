//! AUDIT LOG (migrasi 017): halaman khusus Admin HR — daftar
//! terbaru, filter entitas, pencarian teks sederhana. Penulisan
//! audit ada di services::audit (tidak pernah menggagalkan aksi
//! utama bila gagal).
use crate::auth::AuthUser;
use crate::error::{AppError, AppResult, ValidQuery};
use crate::models::AuditResponse;
use crate::repositories::AuditRepository;
use crate::AppState;
use axum::{extract::State, Json};
use serde::Deserialize;

#[derive(Deserialize)]
pub struct ListQuery {
    pub entitas: Option<String>,
    pub cari: Option<String>,
    pub batas: Option<i64>,
}

pub async fn list(State(st): State<AppState>, user: AuthUser, ValidQuery(q): ValidQuery<ListQuery>) -> AppResult<Json<Vec<AuditResponse>>> {
    if user.peran != "Admin HR" {
        return Err(AppError::Forbidden("hanya Admin HR yang boleh melihat audit log".into()));
    }
    let repo = AuditRepository::new(st.db.clone());
    let batas = q.batas.unwrap_or(200).clamp(1, 1000);
    Ok(Json(repo.list(q.entitas.as_deref(), q.cari.as_deref(), batas).await?))
}

/// Daftar entitas yang pernah tercatat (untuk pemilih filter).
pub async fn entitas(State(st): State<AppState>, user: AuthUser) -> AppResult<Json<Vec<String>>> {
    if user.peran != "Admin HR" {
        return Err(AppError::Forbidden("hanya Admin HR yang boleh melihat audit log".into()));
    }
    let repo = AuditRepository::new(st.db.clone());
    Ok(Json(repo.list_entitas().await?))
}
