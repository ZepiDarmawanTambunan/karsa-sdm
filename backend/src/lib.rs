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
        .route("/auth/sandi", put(handlers::auth::ganti_sandi))
        // Manajemen akun — khusus Admin HR. TIDAK ada register publik:
        // akun hanya dibuat Admin HR lewat POST /pengguna. Akun tidak
        // dihapus, dinonaktifkan lewat PUT /pengguna/:id/status.
        .route("/pengguna", get(handlers::pengguna::list).post(handlers::pengguna::create))
        .route("/pengguna/:id", put(handlers::pengguna::update))
        .route("/pengguna/:id/sandi", put(handlers::pengguna::reset_sandi))
        .route("/pengguna/:id/status", put(handlers::pengguna::update_status))
        .route("/dashboard", get(handlers::dashboard::dashboard))
        .route("/karyawan", get(handlers::karyawan::list).post(handlers::karyawan::create))
        // PENTING: /karyawan/divisi SEBELUM /karyawan/:id agar tidak bentrok.
        // TIDAK ADA route DELETE karyawan: yang berelasi tidak dihapus,
        // melainkan dinonaktifkan lewat PUT /karyawan/:id/status.
        .route("/karyawan/divisi", get(handlers::karyawan::divisi_list))
        // DELETE karyawan secara eksplisit menjawab 405 dalam format
        // error tunggal: karyawan berelasi TIDAK dihapus, dinonaktifkan.
        .route("/karyawan/:id", get(handlers::karyawan::get_one).put(handlers::karyawan::update)
            .delete(handlers::karyawan::hapus_tidak_didukung))
        .route("/karyawan/:id/status", put(handlers::karyawan::update_status))
        .route("/absensi", get(handlers::absensi::list))
        .route("/absensi/checkin", post(handlers::absensi::checkin))
        .route("/absensi/checkout", post(handlers::absensi::checkout))
        .route("/absensi/rekap", get(handlers::absensi::rekap))
        // Jam kerja (fixed + shift) & roster — migrasi 004.
        .route("/jam-kerja", get(handlers::jam_kerja::list_pola).post(handlers::jam_kerja::create_pola))
        .route("/jam-kerja/:id", put(handlers::jam_kerja::update_pola))
        .route("/jam-kerja/:id/status", put(handlers::jam_kerja::update_status_pola))
        .route("/roster", get(handlers::jam_kerja::list_roster).post(handlers::jam_kerja::create_roster))
        .route("/roster/:id", axum::routing::delete(handlers::jam_kerja::delete_roster))
        .route("/cuti", get(handlers::cuti::list).post(handlers::cuti::create))
        // PENTING: /cuti/export didaftarkan SEBELUM /cuti/:id agar tidak bentrok.
        .route("/cuti/export", get(handlers::cuti::export))
        .route("/cuti/:id/status", put(handlers::cuti::update_status))
        .route("/payroll", get(handlers::payroll::list))
        .route("/payroll/generate", post(handlers::payroll::generate))
        .route("/payroll/:id/status", put(handlers::payroll::update_status))
        .route("/lowongan", get(handlers::rekrutmen::list_lowongan).post(handlers::rekrutmen::create_lowongan))
        .route("/lowongan/:id", axum::routing::put(handlers::rekrutmen::update_lowongan))
        .route("/kandidat", get(handlers::rekrutmen::list_kandidat).post(handlers::rekrutmen::create_kandidat))
        .route("/kandidat/:id/tahap", put(handlers::rekrutmen::update_tahap))
        .route("/kinerja", get(handlers::kinerja::list).post(handlers::kinerja::create))
        // Rute statis sebelum pola dinamis kinerja.
        .route("/kinerja/ringkasan-tim", get(handlers::kinerja::ringkasan_tim))
        .route("/health", get(|| async { axum::Json(serde_json::json!({ "status": "ok" })) }));

    Router::new().nest("/api", api).layer(cors).with_state(state)
        // Rute tak dikenal pun menjawab dengan format error tunggal.
        .fallback(|| async {
            crate::error::AppError::respons(axum::http::StatusCode::NOT_FOUND, "NOT_FOUND", "Alamat API tidak ditemukan.")
        })
}

/// Bangun state + app dari DATABASE_URL: koneksi, migrasi berversi, seed.
pub async fn init_app(database_url: &str, jwt_secret: String) -> Router {
    let db = db::connect(database_url).await.expect("koneksi database gagal");
    services::seed::seed_if_empty(db.clone()).await.expect("seed gagal");
    // Seed jam kerja idempotent tersendiri: DB lama yang ter-upgrade
    // (sudah berisi user) tetap mendapat pola tetap + shift bawaan.
    services::seed::seed_jam_kerja(db.clone()).await.expect("seed jam kerja gagal");
    build_app(AppState { db, jwt_secret })
}
