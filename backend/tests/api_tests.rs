//! Integration test: server dijalankan in-process lewat oneshot.
//!
//! Backend database dipilih lewat env `KARSA_TEST_BACKEND`:
//! - tidak diset / `sqlite` (bawaan): DB SQLite file temp unik per test.
//! - `mysql`: database MySQL sementara unik per test di server dari
//!   `KARSA_TEST_MYSQL_BASE` (URL tanpa nama database, mis.
//!   `mysql://user:pass@127.0.0.1:3306`). Nama unik per test menjamin
//!   isolasi antar test; database-database `karsa_test_%` dibersihkan
//!   setelah suite selesai (DROP DATABASE) oleh langkah verifikasi.
//! Suite test yang SAMA berjalan di kedua backend.
use axum::{body::Body, http::{header, Method, Request, StatusCode}, Router};
use karsa_sdm_backend::{init_app, services::payroll::hitung_payroll};
use serde_json::{json, Value};
use tower::ServiceExt;

async fn test_app(name: &str) -> Router {
    let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
    if std::env::var("KARSA_TEST_BACKEND").as_deref() == Ok("mysql") {
        let base = std::env::var("KARSA_TEST_MYSQL_BASE")
            .expect("KARSA_TEST_MYSQL_BASE wajib diset saat KARSA_TEST_BACKEND=mysql");
        let db_name = format!("karsa_test_{}_{}_{}", name, std::process::id(), nanos);
        // Buat database sementara lewat koneksi sqlx ke server (tanpa DB).
        let pool = sqlx::mysql::MySqlPoolOptions::new()
            .max_connections(1)
            .connect(&base)
            .await
            .expect("koneksi MySQL untuk membuat DB tes gagal");
        sqlx::query(&format!("CREATE DATABASE `{db_name}` CHARACTER SET utf8mb4"))
            .execute(&pool)
            .await
            .expect("CREATE DATABASE tes MySQL gagal");
        pool.close().await;
        let url = format!("{}/{db_name}", base.trim_end_matches('/'));
        return init_app(&url, "test-secret".to_string()).await;
    }
    let unique = format!("karsa_test_{}_{}_{}.db", name, std::process::id(), nanos);
    let path = std::env::temp_dir().join(unique);
    let url = format!("sqlite://{}?mode=rwc", path.display());
    init_app(&url, "test-secret".to_string()).await
}

async fn req(app: &Router, method: Method, uri: &str, token: Option<&str>, body: Option<Value>) -> (StatusCode, Value) {
    let mut b = Request::builder().method(method).uri(uri);
    if let Some(t) = token { b = b.header(header::AUTHORIZATION, format!("Bearer {t}")); }
    let req = match body {
        Some(v) => b.header(header::CONTENT_TYPE, "application/json").body(Body::from(v.to_string())).unwrap(),
        None => b.body(Body::empty()).unwrap(),
    };
    let resp = app.clone().oneshot(req).await.unwrap();
    let status = resp.status();
    let bytes = axum::body::to_bytes(resp.into_body(), usize::MAX).await.unwrap();
    let val = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
    (status, val)
}

async fn login(app: &Router, email: &str, password: &str) -> (StatusCode, Value) {
    req(app, Method::POST, "/api/auth/login", None, Some(json!({ "email": email, "password": password }))).await
}
async fn token(app: &Router, email: &str, password: &str) -> String {
    let (s, v) = login(app, email, password).await;
    assert_eq!(s, StatusCode::OK);
    v["token"].as_str().unwrap().to_string()
}

#[tokio::test]
async fn login_sukses_dan_gagal() {
    let app = test_app("login").await;
    let (s, v) = login(&app, "admin@karsa.id", "admin123").await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(v["user"]["peran"], "Admin HR");
    assert_eq!(v["user"]["nama"], "Rani Kusuma");
    assert!(v["token"].as_str().unwrap().len() > 10);

    let (s2, _) = login(&app, "admin@karsa.id", "salah").await;
    assert_eq!(s2, StatusCode::UNAUTHORIZED);

    let t = token(&app, "admin@karsa.id", "admin123").await;
    let (s3, me) = req(&app, Method::GET, "/api/auth/me", Some(&t), None).await;
    assert_eq!(s3, StatusCode::OK);
    assert_eq!(me["email"], "admin@karsa.id");

    let (s4, _) = req(&app, Method::GET, "/api/auth/me", None, None).await;
    assert_eq!(s4, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn crud_karyawan() {
    let app = test_app("crud").await;
    let t = token(&app, "admin@karsa.id", "admin123").await;
    let baru = json!({ "nama": "Tes Orang", "email": "tes.orang@karsa.id", "telepon": "081200000000",
        "divisi": "Teknologi", "jabatan": "Programmer", "status": "Aktif", "tanggal_masuk": "2024-01-15", "gaji_pokok": 9000000 });
    let (s, v) = req(&app, Method::POST, "/api/karyawan", Some(&t), Some(baru.clone())).await;
    assert_eq!(s, StatusCode::OK, "{v}");
    let id = v["id"].as_i64().unwrap();

    let (s, v) = req(&app, Method::GET, &format!("/api/karyawan/{id}"), Some(&t), None).await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(v["nama"], "Tes Orang");

    let mut ubah = baru.clone(); ubah["jabatan"] = json!("Senior Programmer"); ubah["gaji_pokok"] = json!(10500000);
    let (s, v) = req(&app, Method::PUT, &format!("/api/karyawan/{id}"), Some(&t), Some(ubah)).await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(v["jabatan"], "Senior Programmer");
    assert_eq!(v["gaji_pokok"], 10500000);

    let (s, _) = req(&app, Method::DELETE, &format!("/api/karyawan/{id}"), Some(&t), None).await;
    assert_eq!(s, StatusCode::OK);
    let (s, _) = req(&app, Method::GET, &format!("/api/karyawan/{id}"), Some(&t), None).await;
    assert_eq!(s, StatusCode::NOT_FOUND);

    // Validasi: email tanpa @ -> 400
    let mut buruk = baru.clone(); buruk["email"] = json!("bukan-email");
    let (s, _) = req(&app, Method::POST, "/api/karyawan", Some(&t), Some(buruk)).await;
    assert_eq!(s, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn alur_cuti_forbidden_lalu_disetujui() {
    let app = test_app("cuti").await;
    let admin = token(&app, "admin@karsa.id", "admin123").await;
    let karyawan_tok = token(&app, "karyawan@karsa.id", "karyawan123").await;

    let (s, list) = req(&app, Method::GET, "/api/karyawan?search=Dewi", Some(&admin), None).await;
    assert_eq!(s, StatusCode::OK);
    let kid = list[0]["id"].as_i64().unwrap();

    let (s, c) = req(&app, Method::POST, "/api/cuti", Some(&karyawan_tok), Some(json!({
        "karyawan_id": kid, "jenis": "Cuti Tahunan", "tanggal_mulai": "2026-12-01",
        "tanggal_selesai": "2026-12-03", "alasan": "Liburan" }))).await;
    assert_eq!(s, StatusCode::OK, "{c}");
    assert_eq!(c["status"], "Menunggu");
    let cid = c["id"].as_i64().unwrap();

    // Karyawan mencoba menyetujui -> 403
    let (s, _) = req(&app, Method::PUT, &format!("/api/cuti/{cid}/status"), Some(&karyawan_tok), Some(json!({ "status": "Disetujui" }))).await;
    assert_eq!(s, StatusCode::FORBIDDEN);

    // Admin menyetujui -> Disetujui
    let (s, v) = req(&app, Method::PUT, &format!("/api/cuti/{cid}/status"), Some(&admin), Some(json!({ "status": "Disetujui" }))).await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(v["status"], "Disetujui");

    // Export CSV tidak tertukar dengan rute :id
    let (s, _) = req(&app, Method::GET, "/api/cuti/export", Some(&admin), None).await;
    assert_eq!(s, StatusCode::OK);
}

#[tokio::test]
async fn payroll_generate_sesuai_rumus() {
    // Unit: rumus untuk gaji pokok Rp10.000.000
    let h = hitung_payroll(10_000_000);
    assert_eq!(h.tunjangan, 1_000_000);
    assert_eq!(h.bpjs_kesehatan, 100_000);
    assert_eq!(h.bpjs_ketenagakerjaan, 200_000);
    assert_eq!(h.pph21, 550_000); // 5% x (10jt + 1jt), bruto > 5jt
    assert_eq!(h.gaji_bersih, 10_150_000);
    // Di bawah ambang: tanpa PPh21
    assert_eq!(hitung_payroll(4_000_000).pph21, 0);

    let app = test_app("payroll").await;
    let t = token(&app, "admin@karsa.id", "admin123").await;
    let (s, v) = req(&app, Method::POST, "/api/karyawan", Some(&t), Some(json!({
        "nama": "Gaji Contoh", "email": "gaji.contoh@karsa.id", "telepon": "0812",
        "divisi": "Keuangan", "jabatan": "Analis", "status": "Aktif",
        "tanggal_masuk": "2023-03-01", "gaji_pokok": 10000000 }))).await;
    assert_eq!(s, StatusCode::OK);
    let kid = v["id"].as_i64().unwrap();

    let (s, rows) = req(&app, Method::POST, "/api/payroll/generate", Some(&t), Some(json!({ "periode": "2099-01" }))).await;
    assert_eq!(s, StatusCode::OK, "{rows}");
    let row = rows.as_array().unwrap().iter().find(|r| r["karyawan_id"].as_i64() == Some(kid)).expect("payroll karyawan contoh ada");
    assert_eq!(row["tunjangan"], 1_000_000);
    assert_eq!(row["bpjs_kesehatan"], 100_000);
    assert_eq!(row["bpjs_ketenagakerjaan"], 200_000);
    assert_eq!(row["pph21"], 550_000);
    assert_eq!(row["gaji_bersih"], 10_150_000);
    assert_eq!(row["status"], "Proses");

    // Generate ulang periode sama: tidak duplikat
    let (s, rows2) = req(&app, Method::POST, "/api/payroll/generate", Some(&t), Some(json!({ "periode": "2099-01" }))).await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(rows.as_array().unwrap().len(), rows2.as_array().unwrap().len());
}

#[tokio::test]
async fn kandidat_majukan_tahap() {
    let app = test_app("kandidat").await;
    let t = token(&app, "admin@karsa.id", "admin123").await;
    let (s, low) = req(&app, Method::POST, "/api/lowongan", Some(&t), Some(json!({
        "posisi": "UI Designer", "divisi": "Teknologi", "penempatan": "Remote", "status": "Aktif" }))).await;
    assert_eq!(s, StatusCode::OK, "{low}");
    let lid = low["id"].as_i64().unwrap();

    let (s, k) = req(&app, Method::POST, "/api/kandidat", Some(&t), Some(json!({
        "nama": "Calon Satu", "email": "calon.satu@mail.id", "telepon": "0813", "lowongan_id": lid }))).await;
    assert_eq!(s, StatusCode::OK, "{k}");
    assert_eq!(k["tahap"], "Melamar");
    assert_eq!(k["posisi"], "UI Designer");
    let kid = k["id"].as_i64().unwrap();

    let (s, v) = req(&app, Method::PUT, &format!("/api/kandidat/{kid}/tahap"), Some(&t), Some(json!({ "tahap": "Wawancara" }))).await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(v["tahap"], "Wawancara");

    let (s, lows) = req(&app, Method::GET, "/api/lowongan", Some(&t), None).await;
    assert_eq!(s, StatusCode::OK);
    let found = lows.as_array().unwrap().iter().find(|l| l["id"].as_i64() == Some(lid)).unwrap();
    assert_eq!(found["jumlah_kandidat"], 1);
}

#[tokio::test]
async fn dashboard_dari_database() {
    let app = test_app("dashboard").await;
    let t = token(&app, "admin@karsa.id", "admin123").await;
    let (s, d) = req(&app, Method::GET, "/api/dashboard", Some(&t), None).await;
    assert_eq!(s, StatusCode::OK, "{d}");
    assert_eq!(d["total_karyawan"], 16);
    assert_eq!(d["lowongan_aktif"], 4);
    assert!(d["pengajuan_menunggu_jumlah"].as_i64().unwrap() >= 1);
    assert_eq!(d["grafik_kehadiran"].as_array().unwrap().len(), 7);
    assert_eq!(d["onboarding"].as_array().unwrap().len(), 3);
    assert!(!d["jadwal_wawancara"].as_array().unwrap().is_empty());
}
