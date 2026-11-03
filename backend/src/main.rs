use karsa_sdm_backend::init_app;

#[tokio::main]
async fn main() {
    let _ = dotenvy::dotenv();
    let database_url = std::env::var("DATABASE_URL")
        .unwrap_or_else(|_| "sqlite://karsa.db?mode=rwc".to_string());
    let jwt_secret = std::env::var("JWT_SECRET")
        .unwrap_or_else(|_| "karsa-dev-secret-ganti-di-produksi".to_string());
    let port: u16 = std::env::var("PORT").ok().and_then(|p| p.parse().ok()).unwrap_or(8080);

    let app = init_app(&database_url, jwt_secret).await;
    let addr = format!("0.0.0.0:{port}");
    let listener = tokio::net::TcpListener::bind(&addr).await.expect("bind gagal");
    println!("KARSA SDM backend berjalan di http://localhost:{port} (API di /api)");
    axum::serve(listener, app).await.expect("server gagal");
}
