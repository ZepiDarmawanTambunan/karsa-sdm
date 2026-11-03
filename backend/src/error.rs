use axum::{http::StatusCode, response::{IntoResponse, Response}, Json};
use serde_json::json;

#[derive(Debug)]
pub enum AppError {
    BadRequest(String),
    Unauthorized(String),
    Forbidden(String),
    NotFound(String),
    Db(sea_orm::DbErr),
    Internal(String),
}
impl AppError {
    pub fn bad(msg: impl Into<String>) -> Self { Self::BadRequest(msg.into()) }
    pub fn not_found(msg: impl Into<String>) -> Self { Self::NotFound(msg.into()) }
}
impl From<sea_orm::DbErr> for AppError {
    fn from(e: sea_orm::DbErr) -> Self { Self::Db(e) }
}
impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        let (code, msg) = match self {
            Self::BadRequest(m) => (StatusCode::BAD_REQUEST, m),
            Self::Unauthorized(m) => (StatusCode::UNAUTHORIZED, m),
            Self::Forbidden(m) => (StatusCode::FORBIDDEN, m),
            Self::NotFound(m) => (StatusCode::NOT_FOUND, m),
            Self::Db(e) => (StatusCode::INTERNAL_SERVER_ERROR, format!("database: {e}")),
            Self::Internal(m) => (StatusCode::INTERNAL_SERVER_ERROR, m),
        };
        (code, Json(json!({ "error": msg }))).into_response()
    }
}
pub type AppResult<T> = Result<T, AppError>;

pub fn require_non_empty(v: &str, field: &str) -> AppResult<()> {
    if v.trim().is_empty() { return Err(AppError::bad(format!("{field} wajib diisi"))); }
    Ok(())
}
pub fn require_email(v: &str) -> AppResult<()> {
    require_non_empty(v, "email")?;
    if !v.contains('@') { return Err(AppError::bad("email tidak valid: harus berisi @")); }
    Ok(())
}
