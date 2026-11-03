pub mod auth;
pub mod db;
pub mod entities;
pub mod error;
pub mod handlers;
pub mod models;
pub mod repositories;
pub mod services;

use axum::{routing::{get, post, put}, Router};
use sea_orm::DatabaseConnection;
use tower_http::cors::{Any, CorsLayer};

#[derive(Clone)]
pub struct AppState {
    pub db: DatabaseConnection,
    pub jwt_secret: String,
}

pub fn build_app(state: AppState) -> Router {
    let cors = CorsLayer::new()
        .allow_origin(["http://localhost:3000".parse().unwrap()])
        .allow_methods(Any)
        .allow_headers(Any);

    let api = Router::new()
        .route("/auth/login", post(handlers::auth::login))
        .route("/auth/me", get(handlers::auth::me))
        .route("/dashboard", get(handlers::dashboard::dashboard))
        .route("/karyawan", get(handlers::karyawan::list).post(handlers::karyawan::create))
        .route("/karyawan/:id", get(handlers::karyawan::get_one).put(handlers::karyawan::update).delete(handlers::karyawan::remove))
        .route("/absensi", get(handlers::absensi::list))
        .route("/absensi/checkin", post(handlers::absensi::checkin))
        .route("/absensi/checkout", post(handlers::absensi::checkout))
        .route("/absensi/rekap", get(handlers::absensi::rekap))
        .route("/cuti", get(handlers::cuti::list).post(handlers::cuti::create))
        // PENTING: /cuti/export didaftarkan SEBELUM /cuti/:id agar tidak bentrok.
        .route("/cuti/export", get(handlers::cuti::export))
        .route("/cuti/:id/status", put(handlers::cuti::update_status))
        .route("/payroll", get(handlers::payroll::list))
        .route("/payroll/generate", post(handlers::payroll::generate))
        .route("/payroll/:id/status", put(handlers::payroll::update_status))
        .route("/lowongan", get(handlers::rekrutmen::list_lowongan).post(handlers::rekrutmen::create_lowongan))
        .route("/kandidat", get(handlers::rekrutmen::list_kandidat).post(handlers::rekrutmen::create_kandidat))
        .route("/kandidat/:id/tahap", put(handlers::rekrutmen::update_tahap))
        .route("/kinerja", get(handlers::kinerja::list).post(handlers::kinerja::create))
        // Rute statis sebelum pola dinamis kinerja.
        .route("/kinerja/ringkasan-tim", get(handlers::kinerja::ringkasan_tim))
        .route("/health", get(|| async { axum::Json(serde_json::json!({ "status": "ok" })) }));

    Router::new().nest("/api", api).layer(cors).with_state(state)
}

/// Bangun state + app dari DATABASE_URL: koneksi, migrasi berversi, seed.
pub async fn init_app(database_url: &str, jwt_secret: String) -> Router {
    let db = db::connect(database_url).await.expect("koneksi database gagal");
    services::seed::seed_if_empty(db.clone()).await.expect("seed gagal");
    build_app(AppState { db, jwt_secret })
}
