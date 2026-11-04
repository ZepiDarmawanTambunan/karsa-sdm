//! Format error TUNGGAL untuk seluruh API. Setiap respons gagal — dari
//! handler, validator, extractor body, rute tak dikenal (404), maupun
//! metode salah (405) — memakai bentuk JSON yang sama persis:
//!
//! ```text
//! { "error": { "code": "<KODE>", "message": "<pesan Bahasa Indonesia>" } }
//! ```
//!
//! Kode yang dipakai: VALIDATION_ERROR (400), UNAUTHORIZED (401),
//! FORBIDDEN (403), NOT_FOUND (404), METHOD_NOT_ALLOWED (405),
//! CONFLICT (409), PAYLOAD_TOO_LARGE (413),
//! UNSUPPORTED_MEDIA_TYPE (415), INTERNAL_ERROR (500).
//! Kesalahan database/internal TIDAK PERNAH dibocorkan mentah ke klien:
//! detailnya dicatat di log server (stderr) dan klien hanya menerima
//! pesan umum. 500 hanya untuk kesalahan server sungguhan.
use axum::{
    async_trait,
    extract::{FromRequest, FromRequestParts, Query, Request},
    http::{request::Parts, StatusCode},
    response::{IntoResponse, Response},
    Json,
};
use serde_json::json;

#[derive(Debug)]
pub enum AppError {
    BadRequest(String),
    Unauthorized(String),
    Forbidden(String),
    NotFound(String),
    Conflict(String),
    PayloadTooLarge(String),
    UnsupportedMediaType(String),
    Db(sea_orm::DbErr),
    Internal(String),
}
impl AppError {
    pub fn bad(msg: impl Into<String>) -> Self { Self::BadRequest(msg.into()) }
    pub fn not_found(msg: impl Into<String>) -> Self { Self::NotFound(msg.into()) }
    pub fn conflict(msg: impl Into<String>) -> Self { Self::Conflict(msg.into()) }
    /// Bangun respons error JSON tunggal (dipakai juga oleh fallback rute).
    pub fn respons(status: StatusCode, code: &str, message: &str) -> Response {
        (status, Json(json!({ "error": { "code": code, "message": message } }))).into_response()
    }
}
impl From<sea_orm::DbErr> for AppError {
    fn from(e: sea_orm::DbErr) -> Self { Self::Db(e) }
}
impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        let (code, kode, msg) = match self {
            Self::BadRequest(m) => (StatusCode::BAD_REQUEST, "VALIDATION_ERROR", m),
            Self::Unauthorized(m) => (StatusCode::UNAUTHORIZED, "UNAUTHORIZED", m),
            Self::Forbidden(m) => (StatusCode::FORBIDDEN, "FORBIDDEN", m),
            Self::NotFound(m) => (StatusCode::NOT_FOUND, "NOT_FOUND", m),
            Self::Conflict(m) => (StatusCode::CONFLICT, "CONFLICT", m),
            Self::PayloadTooLarge(m) => (StatusCode::PAYLOAD_TOO_LARGE, "PAYLOAD_TOO_LARGE", m),
            Self::UnsupportedMediaType(m) => (StatusCode::UNSUPPORTED_MEDIA_TYPE, "UNSUPPORTED_MEDIA_TYPE", m),
            Self::Db(e) => {
                eprintln!("[karsa-api] kesalahan database: {e}");
                (StatusCode::INTERNAL_SERVER_ERROR, "INTERNAL_ERROR",
                 "Terjadi kesalahan pada server. Silakan coba lagi; bila berlanjut, hubungi administrator.".to_string())
            }
            Self::Internal(m) => {
                eprintln!("[karsa-api] kesalahan internal: {m}");
                (StatusCode::INTERNAL_SERVER_ERROR, "INTERNAL_ERROR",
                 "Terjadi kesalahan pada server. Silakan coba lagi; bila berlanjut, hubungi administrator.".to_string())
            }
        };
        Self::respons(code, kode, &msg)
    }
}
pub type AppResult<T> = Result<T, AppError>;

pub fn require_non_empty(v: &str, field: &str) -> AppResult<()> {
    if v.trim().is_empty() { return Err(AppError::bad(format!("{field} wajib diisi"))); }
    Ok(())
}
pub fn require_email(v: &str) -> AppResult<()> {
    crate::services::validasi::validasi_email(v)
}

/// Extractor JSON yang memetakan body rusak/field hilang ke format error
/// tunggal (400 VALIDATION_ERROR), menggantikan penolakan bawaan Axum
/// yang berupa teks polos. Pesan untuk klien bersifat umum (tanpa detail
/// internal serializer); penyebab teknis dicatat di log server.
pub struct ValidJson<T>(pub T);

#[async_trait]
impl<S, T> FromRequest<S> for ValidJson<T>
where
    S: Send + Sync,
    T: serde::de::DeserializeOwned,
{
    type Rejection = AppError;
    async fn from_request(req: Request, state: &S) -> Result<Self, Self::Rejection> {
        match Json::<T>::from_request(req, state).await {
            Ok(Json(v)) => Ok(ValidJson(v)),
            Err(e) => {
                eprintln!("[karsa-api] body JSON ditolak: {e}");
                Err(AppError::bad("Isi permintaan tidak valid: kirim JSON lengkap dengan semua field wajib bertipe benar."))
            }
        }
    }
}

/// Extractor Query yang memetakan penolakan deserialisasi bawaan Axum
/// (mis. `?karyawan_id=abc` untuk field angka, atau query string rusak)
/// ke format error tunggal (400 VALIDATION_ERROR) — pasangan ValidJson
/// untuk parameter query. Semua handler GET ber-parameter memakai ini,
/// tidak ada lagi teks penolakan Query bawaan yang bocor ke klien.
pub struct ValidQuery<T>(pub T);

#[async_trait]
impl<S, T> FromRequestParts<S> for ValidQuery<T>
where
    S: Send + Sync,
    T: serde::de::DeserializeOwned,
{
    type Rejection = AppError;
    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, Self::Rejection> {
        match Query::<T>::from_request_parts(parts, state).await {
            Ok(Query(v)) => Ok(ValidQuery(v)),
            Err(e) => {
                eprintln!("[karsa-api] query ditolak: {e}");
                Err(AppError::bad("Parameter query tidak valid: pastikan nilai parameter bertipe benar (parameter id harus berupa angka)."))
            }
        }
    }
}
