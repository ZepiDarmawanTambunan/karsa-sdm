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
use karsa_sdm_backend::init_app;
use serde_json::{json, Value};
use tower::ServiceExt;

async fn test_app(name: &str) -> Router {
    // Folder unggahan dokumen: unik per PROSES test run (pid), dipakai
    // bersama semua test di run ini — nama berkas UUID membuat tidak
    // ada tabrakan antar test, dan penyetelan env yang sama dari
    // banyak thread test tidak saling menimpa nilai berbeda.
    let upload_dir = std::env::temp_dir().join(format!("karsa-upload-test-{}", std::process::id()));
    std::env::set_var("UPLOAD_DIR", upload_dir.display().to_string());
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

async fn req_raw(app: &Router, method: Method, uri: &str, token: Option<&str>, raw: &str) -> (StatusCode, Value) {
    let mut b = Request::builder().method(method).uri(uri);
    if let Some(t) = token { b = b.header(header::AUTHORIZATION, format!("Bearer {t}")); }
    let req = b.header(header::CONTENT_TYPE, "application/json").body(Body::from(raw.to_string())).unwrap();
    let resp = app.clone().oneshot(req).await.unwrap();
    let status = resp.status();
    let bytes = axum::body::to_bytes(resp.into_body(), usize::MAX).await.unwrap();
    (status, serde_json::from_slice(&bytes).unwrap_or(Value::Null))
}

/// Bentuk error TUNGGAL yang wajib dipakai semua respons gagal.
fn assert_format_error(v: &Value) {
    assert!(v["error"]["code"].as_str().is_some_and(|c| !c.is_empty()), "format error harus punya error.code: {v}");
    assert!(v["error"]["message"].as_str().is_some_and(|m| !m.is_empty()), "format error harus punya error.message: {v}");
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

    // DELETE karyawan TIDAK ADA lagi: 405, dan barisnya TETAP ada
    // (penggantinya adalah penonaktifan lewat /karyawan/:id/status).
    let (s, v) = req(&app, Method::DELETE, &format!("/api/karyawan/{id}"), Some(&t), None).await;
    assert_eq!(s, StatusCode::METHOD_NOT_ALLOWED, "{v}");
    assert_format_error(&v);
    let (s, v) = req(&app, Method::GET, &format!("/api/karyawan/{id}"), Some(&t), None).await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(v["nama"], "Tes Orang");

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
    // Alur BERJENJANG (Bab 7): Dewi punya atasan (Budi) pada seed ->
    // pengajuan mulai di tingkat atasan, label ramah ikut respons.
    assert_eq!(c["status"], "MENUNGGU_ATASAN");
    assert_eq!(c["status_label"], "Menunggu Atasan");
    let cid = c["id"].as_i64().unwrap();

    // Karyawan (bukan atasan) mencoba menyetujui -> 403
    let (s, _) = req(&app, Method::PUT, &format!("/api/cuti/{cid}/status"), Some(&karyawan_tok), Some(json!({ "status": "Disetujui" }))).await;
    assert_eq!(s, StatusCode::FORBIDDEN);

    // Atasan (akun Manajer tertaut Budi, atasan Dewi) menyetujui ->
    // naik ke tingkat HR, BELUM final.
    let manajer = token(&app, "manajer@karsa.id", "manajer123").await;
    let (s, v) = req(&app, Method::PUT, &format!("/api/cuti/{cid}/status"), Some(&manajer), Some(json!({ "status": "Disetujui" }))).await;
    assert_eq!(s, StatusCode::OK, "{v}");
    assert_eq!(v["status"], "MENUNGGU_HR");
    assert_eq!(v["status_label"], "Menunggu HR");

    // Admin HR menyetujui tingkat 2 -> Disetujui (final).
    let (s, v) = req(&app, Method::PUT, &format!("/api/cuti/{cid}/status"), Some(&admin), Some(json!({ "status": "Disetujui" }))).await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(v["status"], "Disetujui");

    // Saldo Cuti Tahunan Dewi terkonsumsi 3 hari kerja (1-3 Des 2026):
    // kuota 12 -> sisa 9.
    let (s, saldo) = req(&app, Method::GET, &format!("/api/karyawan/{kid}/saldo-cuti?tahun=2026"), Some(&admin), None).await;
    assert_eq!(s, StatusCode::OK, "{saldo}");
    let tahunan = saldo.as_array().unwrap().iter().find(|r| r["jenis_kode"] == "TAHUNAN").expect("saldo tahunan ada");
    assert_eq!(tahunan["terpakai"], 3.0);
    assert_eq!(tahunan["sisa"], 9.0);

    // Export CSV tidak tertukar dengan rute :id
    let (s, _) = req(&app, Method::GET, "/api/cuti/export", Some(&admin), None).await;
    assert_eq!(s, StatusCode::OK);
}

#[tokio::test]
async fn payroll_generate_sesuai_rumus() {
    // Payroll RESMI (Bab 4): parameter + TER. Karyawan baru pokok
    // Rp10.000.000, TK/0, tanpa komponen:
    // dasar BPJS 10jt; JKK 0,54% = 54.000; JKM 0,3% = 30.000;
    // bruto pajak 10.084.000 -> TER A 2,25% -> PPh 226.890;
    // Kes karyawan 100.000; JHT 200.000; JP 100.000;
    // bersih 10.000.000 - 100.000 - 300.000 - 226.890 = 9.373.110.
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
    assert_eq!(row["tunjangan"], 0);
    assert_eq!(row["bpjs_kesehatan"], 100_000);
    assert_eq!(row["bpjs_ketenagakerjaan"], 300_000); // JHT 200rb + JP 100rb
    assert_eq!(row["pph21"], 226_890);
    assert_eq!(row["gaji_bersih"], 9_373_110);
    assert_eq!(row["bruto_pajak"], 10_084_000);
    assert_eq!(row["status"], "Proses");
    // Rincian snapshot tersimpan per baris.
    assert!(row["detail"].as_array().is_some_and(|d| d.iter().any(|x| x["nama"].as_str().is_some_and(|n| n.starts_with("PPh 21")))), "{row}");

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
    // Total karyawan dashboard = yang BUKAN Nonaktif: 16 seed - 1 Nonaktif = 15.
    assert_eq!(d["total_karyawan"], 15);
    assert_eq!(d["lowongan_aktif"], 4);
    assert!(d["pengajuan_menunggu_jumlah"].as_i64().unwrap() >= 1);
    assert_eq!(d["grafik_kehadiran"].as_array().unwrap().len(), 7);
    assert_eq!(d["onboarding"].as_array().unwrap().len(), 3);
    assert!(!d["jadwal_wawancara"].as_array().unwrap().is_empty());
}

#[tokio::test]
async fn nonaktif_semantik_dan_divisi_dinamis() {
    let app = test_app("nonaktif").await;
    let admin = token(&app, "admin@karsa.id", "admin123").await;
    let manajer = token(&app, "manajer@karsa.id", "manajer123").await;
    let kary = token(&app, "karyawan@karsa.id", "karyawan123").await;

    // Karyawan baru dengan divisi yang BELUM pernah ada: "Logistik".
    let (s, v) = req(&app, Method::POST, "/api/karyawan", Some(&admin), Some(json!({
        "nama": "Logi Pramudya", "email": "logi.pramudya@karsa.id", "telepon": "081299900001",
        "divisi": "Logistik", "jabatan": "Koordinator Gudang", "status": "Aktif",
        "tanggal_masuk": "2024-02-01", "gaji_pokok": 8000000 }))).await;
    assert_eq!(s, StatusCode::OK, "{v}");
    let kid = v["id"].as_i64().unwrap();

    // Divisi dinamis: endpoint memuat "Logistik" + divisi seed.
    let (s, divs) = req(&app, Method::GET, "/api/karyawan/divisi", Some(&admin), None).await;
    assert_eq!(s, StatusCode::OK, "{divs}");
    let divs: Vec<&str> = divs.as_array().unwrap().iter().map(|d| d.as_str().unwrap()).collect();
    assert!(divs.contains(&"Logistik"), "divisi baru harus muncul: {divs:?}");
    assert!(divs.contains(&"Teknologi") && divs.contains(&"Produksi"));

    // Filter divisi baru bekerja.
    let (s, rows) = req(&app, Method::GET, "/api/karyawan?divisi=Logistik", Some(&admin), None).await;
    assert_eq!(s, StatusCode::OK);
    assert!(rows.as_array().unwrap().iter().any(|r| r["id"].as_i64() == Some(kid)));

    // Riwayat dibuat saat aktif: check-in, cuti, payroll.
    let (s, ci) = req(&app, Method::POST, "/api/absensi/checkin", Some(&admin), Some(json!({ "karyawan_id": kid }))).await;
    assert_eq!(s, StatusCode::OK, "{ci}");
    assert_eq!(ci["divisi"], "Logistik");
    let (s, ct) = req(&app, Method::POST, "/api/cuti", Some(&admin), Some(json!({
        "karyawan_id": kid, "jenis": "Cuti Tahunan", "tanggal_mulai": "2026-12-10",
        "tanggal_selesai": "2026-12-12", "alasan": "Liburan" }))).await;
    assert_eq!(s, StatusCode::OK, "{ct}");
    let (s, rows) = req(&app, Method::POST, "/api/payroll/generate", Some(&admin), Some(json!({ "periode": "2099-03" }))).await;
    assert_eq!(s, StatusCode::OK, "{rows}");
    assert!(rows.as_array().unwrap().iter().any(|r| r["karyawan_id"].as_i64() == Some(kid)));

    // Total dashboard sebelum nonaktif.
    let (s, d) = req(&app, Method::GET, "/api/dashboard", Some(&admin), None).await;
    assert_eq!(s, StatusCode::OK);
    let total_awal = d["total_karyawan"].as_i64().unwrap();

    // Peran selain Admin HR tidak boleh mengubah status -> 403.
    for tok in [&manajer, &kary] {
        let (s, v) = req(&app, Method::PUT, &format!("/api/karyawan/{kid}/status"), Some(tok), Some(json!({ "status": "Nonaktif" }))).await;
        assert_eq!(s, StatusCode::FORBIDDEN, "{v}");
        assert_format_error(&v);
    }
    // Status di luar enum -> 400.
    let (s, v) = req(&app, Method::PUT, &format!("/api/karyawan/{kid}/status"), Some(&admin), Some(json!({ "status": "Pensiun" }))).await;
    assert_eq!(s, StatusCode::BAD_REQUEST, "{v}");
    assert_format_error(&v);

    // Admin menonaktifkan -> 200, status Nonaktif.
    let (s, v) = req(&app, Method::PUT, &format!("/api/karyawan/{kid}/status"), Some(&admin), Some(json!({ "status": "Nonaktif" }))).await;
    assert_eq!(s, StatusCode::OK, "{v}");
    assert_eq!(v["status"], "Nonaktif");

    // (a) Baris & riwayat TETAP ada dan terbaca.
    let (s, v) = req(&app, Method::GET, &format!("/api/karyawan/{kid}"), Some(&admin), None).await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(v["status"], "Nonaktif");
    let (s, rows) = req(&app, Method::GET, &format!("/api/absensi?karyawan_id={kid}"), Some(&admin), None).await;
    assert_eq!(s, StatusCode::OK);
    assert!(!rows.as_array().unwrap().is_empty(), "riwayat absensi harus tetap ada");
    let (s, rows) = req(&app, Method::GET, "/api/cuti", Some(&admin), None).await;
    assert_eq!(s, StatusCode::OK);
    assert!(rows.as_array().unwrap().iter().any(|r| r["karyawan_id"].as_i64() == Some(kid)), "riwayat cuti harus tetap ada");
    let (s, rows) = req(&app, Method::GET, "/api/payroll?periode=2099-03", Some(&admin), None).await;
    assert_eq!(s, StatusCode::OK);
    assert!(rows.as_array().unwrap().iter().any(|r| r["karyawan_id"].as_i64() == Some(kid)), "riwayat payroll harus tetap ada");

    // (b) Tersaring via filter status Nonaktif.
    let (s, rows) = req(&app, Method::GET, "/api/karyawan?status=Nonaktif", Some(&admin), None).await;
    assert_eq!(s, StatusCode::OK);
    assert!(rows.as_array().unwrap().iter().any(|r| r["id"].as_i64() == Some(kid)));

    // (c) Total dashboard turun tepat 1.
    let (s, d) = req(&app, Method::GET, "/api/dashboard", Some(&admin), None).await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(d["total_karyawan"].as_i64().unwrap(), total_awal - 1);

    // (e) Check-in ditolak, (f) cuti baru ditolak.
    let (s, v) = req(&app, Method::POST, "/api/absensi/checkin", Some(&admin), Some(json!({ "karyawan_id": kid }))).await;
    assert_eq!(s, StatusCode::BAD_REQUEST, "{v}");
    assert_format_error(&v);
    let (s, v) = req(&app, Method::POST, "/api/cuti", Some(&admin), Some(json!({
        "karyawan_id": kid, "jenis": "Cuti Tahunan", "tanggal_mulai": "2027-01-04",
        "tanggal_selesai": "2027-01-05", "alasan": "Coba lagi" }))).await;
    assert_eq!(s, StatusCode::BAD_REQUEST, "{v}");
    assert_format_error(&v);

    // (d) Generate payroll periode baru MELEWATI yang Nonaktif.
    let (s, rows) = req(&app, Method::POST, "/api/payroll/generate", Some(&admin), Some(json!({ "periode": "2099-04" }))).await;
    assert_eq!(s, StatusCode::OK, "{rows}");
    assert!(!rows.as_array().unwrap().iter().any(|r| r["karyawan_id"].as_i64() == Some(kid)), "payroll tidak boleh memuat karyawan Nonaktif");

    // (g) Aktifkan kembali memulihkan: cuti bisa diajukan, payroll masuk lagi.
    let (s, v) = req(&app, Method::PUT, &format!("/api/karyawan/{kid}/status"), Some(&admin), Some(json!({ "status": "Aktif" }))).await;
    assert_eq!(s, StatusCode::OK, "{v}");
    assert_eq!(v["status"], "Aktif");
    let (s, _) = req(&app, Method::POST, "/api/cuti", Some(&admin), Some(json!({
        "karyawan_id": kid, "jenis": "Cuti Tahunan", "tanggal_mulai": "2027-02-01",
        "tanggal_selesai": "2027-02-02", "alasan": "Setelah aktif lagi" }))).await;
    assert_eq!(s, StatusCode::OK);
    let (s, rows) = req(&app, Method::POST, "/api/payroll/generate", Some(&admin), Some(json!({ "periode": "2099-04" }))).await;
    assert_eq!(s, StatusCode::OK);
    assert!(rows.as_array().unwrap().iter().any(|r| r["karyawan_id"].as_i64() == Some(kid)), "setelah aktif, payroll harus memuat lagi");
    let (s, d) = req(&app, Method::GET, "/api/dashboard", Some(&admin), None).await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(d["total_karyawan"].as_i64().unwrap(), total_awal);
}

#[tokio::test]
async fn validasi_dan_format_error_konsisten() {
    let app = test_app("validasi").await;
    let admin = token(&app, "admin@karsa.id", "admin123").await;
    let dasar = json!({ "nama": "Valid Orang", "email": "valid.orang@karsa.id", "telepon": "0812",
        "divisi": "Teknologi", "jabatan": "Programmer", "status": "Aktif",
        "tanggal_masuk": "2024-01-15", "gaji_pokok": 9000000 });

    // Email tidak valid -> 400 format tunggal.
    let mut b = dasar.clone(); b["email"] = json!("bukan-email-sama-sekali");
    let (s, v) = req(&app, Method::POST, "/api/karyawan", Some(&admin), Some(b)).await;
    assert_eq!(s, StatusCode::BAD_REQUEST, "{v}");
    assert_format_error(&v);
    assert_eq!(v["error"]["code"], "VALIDATION_ERROR");

    // Gaji <= 0 -> 400.
    let mut b = dasar.clone(); b["gaji_pokok"] = json!(0);
    let (s, v) = req(&app, Method::POST, "/api/karyawan", Some(&admin), Some(b)).await;
    assert_eq!(s, StatusCode::BAD_REQUEST, "{v}");
    assert_format_error(&v);

    // Tanggal masuk tidak valid -> 400.
    let mut b = dasar.clone(); b["tanggal_masuk"] = json!("2024-13-40");
    let (s, v) = req(&app, Method::POST, "/api/karyawan", Some(&admin), Some(b)).await;
    assert_eq!(s, StatusCode::BAD_REQUEST, "{v}");
    assert_format_error(&v);

    // Buat yang sah, lalu email DUPLIKAT -> 409 CONFLICT.
    let (s, v) = req(&app, Method::POST, "/api/karyawan", Some(&admin), Some(dasar.clone())).await;
    assert_eq!(s, StatusCode::OK, "{v}");
    let kid = v["id"].as_i64().unwrap();
    let (s, v) = req(&app, Method::POST, "/api/karyawan", Some(&admin), Some(dasar.clone())).await;
    assert_eq!(s, StatusCode::CONFLICT, "{v}");
    assert_format_error(&v);
    assert_eq!(v["error"]["code"], "CONFLICT");

    // Cuti tanggal terbalik -> 400.
    let (s, v) = req(&app, Method::POST, "/api/cuti", Some(&admin), Some(json!({
        "karyawan_id": kid, "jenis": "Cuti Tahunan", "tanggal_mulai": "2026-12-10",
        "tanggal_selesai": "2026-12-01", "alasan": "Terbalik" }))).await;
    assert_eq!(s, StatusCode::BAD_REQUEST, "{v}");
    assert_format_error(&v);

    // karyawan_id tidak ada -> 404 NOT_FOUND (pilihan terdokumentasi).
    let (s, v) = req(&app, Method::POST, "/api/cuti", Some(&admin), Some(json!({
        "karyawan_id": 999999, "jenis": "Cuti Tahunan", "tanggal_mulai": "2026-12-01",
        "tanggal_selesai": "2026-12-02", "alasan": "Tidak ada orangnya" }))).await;
    assert_eq!(s, StatusCode::NOT_FOUND, "{v}");
    assert_format_error(&v);
    assert_eq!(v["error"]["code"], "NOT_FOUND");

    // Skor kinerja > 100 -> 400; karyawan_id kinerja tidak ada -> 404.
    let (s, v) = req(&app, Method::POST, "/api/kinerja", Some(&admin), Some(json!({
        "karyawan_id": kid, "periode": "2099-01", "skor": 101, "catatan": "Kelebihan" }))).await;
    assert_eq!(s, StatusCode::BAD_REQUEST, "{v}");
    assert_format_error(&v);
    let (s, v) = req(&app, Method::POST, "/api/kinerja", Some(&admin), Some(json!({
        "karyawan_id": 999999, "periode": "2099-01", "skor": 80, "catatan": "Tidak ada" }))).await;
    assert_eq!(s, StatusCode::NOT_FOUND, "{v}");
    assert_format_error(&v);

    // lowongan_id tidak ada -> 404; tahap asal-asalan -> 400.
    let (s, lows) = req(&app, Method::GET, "/api/lowongan", Some(&admin), None).await;
    assert_eq!(s, StatusCode::OK);
    let lid = lows[0]["id"].as_i64().unwrap();
    let (s, v) = req(&app, Method::POST, "/api/kandidat", Some(&admin), Some(json!({
        "nama": "Pelamar Hantu", "email": "hantu@mail.id", "lowongan_id": 999999 }))).await;
    assert_eq!(s, StatusCode::NOT_FOUND, "{v}");
    assert_format_error(&v);
    let (s, k) = req(&app, Method::POST, "/api/kandidat", Some(&admin), Some(json!({
        "nama": "Pelamar Uji", "email": "pelamar.uji@mail.id", "lowongan_id": lid }))).await;
    assert_eq!(s, StatusCode::OK, "{k}");
    let kand_id = k["id"].as_i64().unwrap();
    let (s, v) = req(&app, Method::PUT, &format!("/api/kandidat/{kand_id}/tahap"), Some(&admin), Some(json!({ "tahap": "Terbang" }))).await;
    assert_eq!(s, StatusCode::BAD_REQUEST, "{v}");
    assert_format_error(&v);

    // Periode payroll format salah -> 400.
    let (s, v) = req(&app, Method::POST, "/api/payroll/generate", Some(&admin), Some(json!({ "periode": "2099-13" }))).await;
    assert_eq!(s, StatusCode::BAD_REQUEST, "{v}");
    assert_format_error(&v);

    // Body JSON rusak -> 400 format tunggal juga (bukan teks polos Axum).
    let (s, v) = req_raw(&app, Method::POST, "/api/karyawan", Some(&admin), "{ini bukan json").await;
    assert_eq!(s, StatusCode::BAD_REQUEST, "{v}");
    assert_format_error(&v);

    // Rute tak dikenal -> 404 format tunggal.
    let (s, v) = req(&app, Method::GET, "/api/tidak-ada-rute-ini", Some(&admin), None).await;
    assert_eq!(s, StatusCode::NOT_FOUND, "{v}");
    assert_format_error(&v);
}

#[tokio::test]
async fn snapshot_riwayat_tidak_berubah() {
    let app = test_app("snapshot").await;
    let admin = token(&app, "admin@karsa.id", "admin123").await;

    // Karyawan di divisi Keuangan, gaji Rp8 jt.
    let buat = json!({ "nama": "Snap Orang", "email": "snap.orang@karsa.id", "telepon": "0812",
        "divisi": "Keuangan", "jabatan": "Staff Keuangan", "status": "Aktif",
        "tanggal_masuk": "2023-05-01", "gaji_pokok": 8000000 });
    let (s, v) = req(&app, Method::POST, "/api/karyawan", Some(&admin), Some(buat.clone())).await;
    assert_eq!(s, StatusCode::OK, "{v}");
    let kid = v["id"].as_i64().unwrap();

    // Payroll dibuat saat divisi Keuangan & gaji 8 jt.
    let (s, rows) = req(&app, Method::POST, "/api/payroll/generate", Some(&admin), Some(json!({ "periode": "2099-05" }))).await;
    assert_eq!(s, StatusCode::OK, "{rows}");
    let row = rows.as_array().unwrap().iter().find(|r| r["karyawan_id"].as_i64() == Some(kid)).unwrap();
    assert_eq!(row["divisi"], "Keuangan");
    assert_eq!(row["gaji_bersih"], 7558992);

    // Cuti & kinerja dibuat saat divisi Keuangan.
    let (s, ct) = req(&app, Method::POST, "/api/cuti", Some(&admin), Some(json!({
        "karyawan_id": kid, "jenis": "Cuti Tahunan", "tanggal_mulai": "2026-11-10",
        "tanggal_selesai": "2026-11-12", "alasan": "Snapshot" }))).await;
    assert_eq!(s, StatusCode::OK, "{ct}");
    assert_eq!(ct["divisi"], "Keuangan");
    let cid = ct["id"].as_i64().unwrap();
    let (s, kn) = req(&app, Method::POST, "/api/kinerja", Some(&admin), Some(json!({
        "karyawan_id": kid, "periode": "2099-05", "skor": 90, "catatan": "Bagus" }))).await;
    assert_eq!(s, StatusCode::OK, "{kn}");
    assert_eq!(kn["divisi"], "Keuangan");

    // Kandidat melamar ke lowongan berjudul "Desainer Grafis".
    let (s, low) = req(&app, Method::POST, "/api/lowongan", Some(&admin), Some(json!({
        "posisi": "Desainer Grafis", "divisi": "Teknologi", "penempatan": "Remote", "status": "Aktif" }))).await;
    assert_eq!(s, StatusCode::OK, "{low}");
    let lid = low["id"].as_i64().unwrap();
    let (s, kand) = req(&app, Method::POST, "/api/kandidat", Some(&admin), Some(json!({
        "nama": "Pelamar Snap", "email": "pelamar.snap@mail.id", "lowongan_id": lid }))).await;
    assert_eq!(s, StatusCode::OK, "{kand}");
    assert_eq!(kand["posisi"], "Desainer Grafis");
    let kand_id = kand["id"].as_i64().unwrap();

    // MASTER BERUBAH: karyawan pindah divisi + naik gaji; judul lowongan diganti.
    let mut ubah = buat.clone();
    ubah["divisi"] = json!("Teknologi"); ubah["jabatan"] = json!("Tech Lead"); ubah["gaji_pokok"] = json!(20000000);
    let (s, v) = req(&app, Method::PUT, &format!("/api/karyawan/{kid}"), Some(&admin), Some(ubah)).await;
    assert_eq!(s, StatusCode::OK, "{v}");
    assert_eq!(v["divisi"], "Teknologi");
    let (s, v) = req(&app, Method::PUT, &format!("/api/lowongan/{lid}"), Some(&admin), Some(json!({
        "posisi": "Desainer Produk Senior", "divisi": "Teknologi", "penempatan": "Remote", "status": "Aktif" }))).await;
    assert_eq!(s, StatusCode::OK, "{v}");
    assert_eq!(v["posisi"], "Desainer Produk Senior");

    // RIWAYAT TIDAK BERUBAH: payroll tetap divisi & angka lama.
    let (s, rows) = req(&app, Method::GET, "/api/payroll?periode=2099-05", Some(&admin), None).await;
    assert_eq!(s, StatusCode::OK);
    let row = rows.as_array().unwrap().iter().find(|r| r["karyawan_id"].as_i64() == Some(kid)).unwrap();
    assert_eq!(row["divisi"], "Keuangan", "slip lama harus tetap divisi saat dibuat");
    assert_eq!(row["jabatan"], "Staff Keuangan");
    assert_eq!(row["gaji_pokok"], 8000000);
    assert_eq!(row["gaji_bersih"], 7558992);
    // Cuti tetap divisi saat pengajuan.
    let (s, rows) = req(&app, Method::GET, "/api/cuti", Some(&admin), None).await;
    assert_eq!(s, StatusCode::OK);
    let c = rows.as_array().unwrap().iter().find(|r| r["id"].as_i64() == Some(cid)).unwrap();
    assert_eq!(c["divisi"], "Keuangan");
    // Kinerja tetap divisi saat penilaian.
    let (s, rows) = req(&app, Method::GET, "/api/kinerja", Some(&admin), None).await;
    assert_eq!(s, StatusCode::OK);
    let krow = rows.as_array().unwrap().iter().find(|r| r["karyawan_id"].as_i64() == Some(kid)).unwrap();
    assert_eq!(krow["divisi"], "Keuangan");
    // Kandidat tetap judul lowongan saat melamar.
    let (s, rows) = req(&app, Method::GET, "/api/kandidat", Some(&admin), None).await;
    assert_eq!(s, StatusCode::OK);
    let k = rows.as_array().unwrap().iter().find(|r| r["id"].as_i64() == Some(kand_id)).unwrap();
    assert_eq!(k["posisi"], "Desainer Grafis", "riwayat lamaran harus tetap judul lama");
}

#[tokio::test]
async fn akun_hanya_dibuat_admin_dan_nonaktif_memutus_token() {
    let app = test_app("akun").await;
    let admin = token(&app, "admin@karsa.id", "admin123").await;
    let manajer = token(&app, "manajer@karsa.id", "manajer123").await;
    let kary = token(&app, "karyawan@karsa.id", "karyawan123").await;

    // TIDAK ada register publik: rute register tidak dikenal -> 404 format tunggal.
    let (s, v) = req(&app, Method::POST, "/api/auth/register", None, Some(json!({
        "nama": "Daftar Sendiri", "email": "daftar.sendiri@mail.id", "password": "daftar12345" }))).await;
    assert_eq!(s, StatusCode::NOT_FOUND, "{v}");
    assert_format_error(&v);

    // Non-Admin HR -> 403 untuk baca & buat; tanpa token -> 401.
    for tok in [&manajer, &kary] {
        let (s, v) = req(&app, Method::GET, "/api/pengguna", Some(tok), None).await;
        assert_eq!(s, StatusCode::FORBIDDEN, "{v}");
        assert_format_error(&v);
        let (s, v) = req(&app, Method::POST, "/api/pengguna", Some(tok), Some(json!({
            "nama": "Penyusup", "email": "penyusup@mail.id", "password": "penyusup123", "peran": "Karyawan" }))).await;
        assert_eq!(s, StatusCode::FORBIDDEN, "{v}");
    }
    let (s, _) = req(&app, Method::GET, "/api/pengguna", None, None).await;
    assert_eq!(s, StatusCode::UNAUTHORIZED);

    // Daftar akun seed: 3 akun, semua aktif, TANPA password_hash di respons.
    let (s, v) = req(&app, Method::GET, "/api/pengguna", Some(&admin), None).await;
    assert_eq!(s, StatusCode::OK, "{v}");
    assert_eq!(v.as_array().unwrap().len(), 3);
    assert!(!v.to_string().contains("password_hash"), "respons pengguna tidak boleh memuat password_hash: {v}");
    assert!(v.as_array().unwrap().iter().all(|u| u["aktif"] == true));
    let admin_row = v.as_array().unwrap().iter().find(|u| u["email"] == "admin@karsa.id").unwrap();
    assert_eq!(admin_row["karyawan_nama"], "Rani Kusuma");
    let admin_id = admin_row["id"].as_i64().unwrap();

    // Karyawan yang belum tertaut akun: Siti Rahmawati.
    let (s, list) = req(&app, Method::GET, "/api/karyawan?search=Siti", Some(&admin), None).await;
    assert_eq!(s, StatusCode::OK);
    let siti_kid = list[0]["id"].as_i64().unwrap();

    // Validasi buat akun: sandi pendek 400, peran ngawur 400, email buruk 400.
    let (s, v) = req(&app, Method::POST, "/api/pengguna", Some(&admin), Some(json!({
        "nama": "Sandi Pendek", "email": "pendek@mail.id", "password": "abc123", "peran": "Karyawan" }))).await;
    assert_eq!(s, StatusCode::BAD_REQUEST, "{v}");
    assert_format_error(&v);
    let (s, v) = req(&app, Method::POST, "/api/pengguna", Some(&admin), Some(json!({
        "nama": "Peran Ngawur", "email": "ngawur@mail.id", "password": "ngawur12345", "peran": "Direktur" }))).await;
    assert_eq!(s, StatusCode::BAD_REQUEST, "{v}");
    let (s, v) = req(&app, Method::POST, "/api/pengguna", Some(&admin), Some(json!({
        "nama": "Email Buruk", "email": "bukan-email", "password": "buruk12345", "peran": "Karyawan" }))).await;
    assert_eq!(s, StatusCode::BAD_REQUEST, "{v}");

    // Admin membuat akun Manajer tertaut ke Siti -> berhasil & bisa login.
    let (s, v) = req(&app, Method::POST, "/api/pengguna", Some(&admin), Some(json!({
        "nama": "Siti Rahmawati", "email": "siti.akun@karsa.id", "password": "siti12345",
        "peran": "Manajer", "karyawan_id": siti_kid }))).await;
    assert_eq!(s, StatusCode::OK, "{v}");
    assert_eq!(v["peran"], "Manajer");
    assert_eq!(v["aktif"], true);
    assert_eq!(v["karyawan_nama"], "Siti Rahmawati");
    assert!(!v.to_string().contains("password_hash"));
    let siti_uid = v["id"].as_i64().unwrap();
    let siti_tok = token(&app, "siti.akun@karsa.id", "siti12345").await;

    // Email duplikat -> 409; tautan karyawan yang sama -> 409; karyawan tak ada -> 404.
    let (s, v) = req(&app, Method::POST, "/api/pengguna", Some(&admin), Some(json!({
        "nama": "Duplikat", "email": "siti.akun@karsa.id", "password": "duplikat123", "peran": "Karyawan" }))).await;
    assert_eq!(s, StatusCode::CONFLICT, "{v}");
    assert_eq!(v["error"]["code"], "CONFLICT");
    let (s, v) = req(&app, Method::POST, "/api/pengguna", Some(&admin), Some(json!({
        "nama": "Tautan Ganda", "email": "tautan.ganda@mail.id", "password": "tautan12345", "peran": "Karyawan", "karyawan_id": siti_kid }))).await;
    assert_eq!(s, StatusCode::CONFLICT, "{v}");
    let (s, v) = req(&app, Method::POST, "/api/pengguna", Some(&admin), Some(json!({
        "nama": "Tautan Hantu", "email": "tautan.hantu@mail.id", "password": "tautan12345", "peran": "Karyawan", "karyawan_id": 999999 }))).await;
    assert_eq!(s, StatusCode::NOT_FOUND, "{v}");
    assert_format_error(&v);

    // Ubah akun: peran turun ke Karyawan + lepas tautan (karyawan_id null).
    let (s, v) = req(&app, Method::PUT, &format!("/api/pengguna/{siti_uid}"), Some(&admin), Some(json!({
        "nama": "Siti Rahmawati", "email": "siti.akun@karsa.id", "peran": "Karyawan", "karyawan_id": null }))).await;
    assert_eq!(s, StatusCode::OK, "{v}");
    assert_eq!(v["peran"], "Karyawan");
    assert!(v["karyawan_id"].is_null());

    // Reset sandi oleh Admin: sandi lama gagal, sandi baru berhasil.
    let (s, v) = req(&app, Method::PUT, &format!("/api/pengguna/{siti_uid}/sandi"), Some(&admin), Some(json!({ "sandi_baru": "baru12345" }))).await;
    assert_eq!(s, StatusCode::OK, "{v}");
    let (s, _) = login(&app, "siti.akun@karsa.id", "siti12345").await;
    assert_eq!(s, StatusCode::UNAUTHORIZED);
    let siti_tok2 = token(&app, "siti.akun@karsa.id", "baru12345").await;

    // Nonaktifkan akun: token yang beredar LANGSUNG mati & login ditolak
    // dengan pesan khusus nonaktif (kredensial benar).
    let (s, v) = req(&app, Method::PUT, &format!("/api/pengguna/{siti_uid}/status"), Some(&admin), Some(json!({ "aktif": false }))).await;
    assert_eq!(s, StatusCode::OK, "{v}");
    assert_eq!(v["aktif"], false);
    let (s, _) = req(&app, Method::GET, "/api/auth/me", Some(&siti_tok2), None).await;
    assert_eq!(s, StatusCode::UNAUTHORIZED, "token akun nonaktif harus langsung mati");
    let (s, _) = req(&app, Method::GET, "/api/dashboard", Some(&siti_tok), None).await;
    assert_eq!(s, StatusCode::UNAUTHORIZED);
    let (s, v) = login(&app, "siti.akun@karsa.id", "baru12345").await;
    assert_eq!(s, StatusCode::UNAUTHORIZED);
    assert!(v["error"]["message"].as_str().unwrap().contains("dinonaktifkan"), "{v}");
    // Email tak terdaftar tetap pesan generik (status akun tidak bocor).
    let (s, v) = login(&app, "tidak.ada@karsa.id", "apapun12345").await;
    assert_eq!(s, StatusCode::UNAUTHORIZED);
    assert_eq!(v["error"]["message"], "email atau password salah");

    // Aktifkan lagi -> login & token pulih.
    let (s, v) = req(&app, Method::PUT, &format!("/api/pengguna/{siti_uid}/status"), Some(&admin), Some(json!({ "aktif": true }))).await;
    assert_eq!(s, StatusCode::OK, "{v}");
    let siti_tok3 = token(&app, "siti.akun@karsa.id", "baru12345").await;

    // Pengaman: Admin menonaktifkan akunnya SENDIRI -> 400.
    let (s, v) = req(&app, Method::PUT, &format!("/api/pengguna/{admin_id}/status"), Some(&admin), Some(json!({ "aktif": false }))).await;
    assert_eq!(s, StatusCode::BAD_REQUEST, "{v}");
    assert_format_error(&v);
    // Admin yang sama menurunkan peran SENDIRI sebagai Admin HR aktif terakhir -> 400.
    let (s, v) = req(&app, Method::PUT, &format!("/api/pengguna/{admin_id}"), Some(&admin), Some(json!({
        "nama": "Rani Kusuma", "email": "admin@karsa.id", "peran": "Karyawan", "karyawan_id": admin_row["karyawan_id"] }))).await;
    assert_eq!(s, StatusCode::BAD_REQUEST, "{v}");

    // Ganti sandi SENDIRI: sandi lama salah -> 401; sandi baru == lama -> 400;
    // yang benar -> 200 dan login memakai sandi baru.
    let (s, _) = req(&app, Method::PUT, "/api/auth/sandi", Some(&siti_tok3), Some(json!({
        "sandi_lama": "bukan-sandi-saya", "sandi_baru": "ganti12345" }))).await;
    assert_eq!(s, StatusCode::UNAUTHORIZED);
    let (s, v) = req(&app, Method::PUT, "/api/auth/sandi", Some(&siti_tok3), Some(json!({
        "sandi_lama": "baru12345", "sandi_baru": "baru12345" }))).await;
    assert_eq!(s, StatusCode::BAD_REQUEST, "{v}");
    let (s, v) = req(&app, Method::PUT, "/api/auth/sandi", Some(&siti_tok3), Some(json!({
        "sandi_lama": "baru12345", "sandi_baru": "ganti12345" }))).await;
    assert_eq!(s, StatusCode::OK, "{v}");
    let (s, _) = login(&app, "siti.akun@karsa.id", "baru12345").await;
    assert_eq!(s, StatusCode::UNAUTHORIZED);
    let _ = token(&app, "siti.akun@karsa.id", "ganti12345").await;
}

#[tokio::test]
async fn jam_kerja_fixed_shift_roster_dan_snapshot() {
    let app = test_app("jamkerja").await;
    let admin = token(&app, "admin@karsa.id", "admin123").await;
    let manajer = token(&app, "manajer@karsa.id", "manajer123").await;
    let kary = token(&app, "karyawan@karsa.id", "karyawan123").await;
    let today = chrono::Local::now().format("%Y-%m-%d").to_string();

    // Pola seed: 1 TETAP bawaan + 3 shift contoh.
    let (s, pola) = req(&app, Method::GET, "/api/jam-kerja", Some(&admin), None).await;
    assert_eq!(s, StatusCode::OK, "{pola}");
    let nama_pola: Vec<&str> = pola.as_array().unwrap().iter().map(|p| p["nama"].as_str().unwrap()).collect();
    for wajib in ["Tetap (Senin-Jumat)", "Shift Pagi", "Shift Siang", "Shift Malam"] {
        assert!(nama_pola.contains(&wajib), "pola seed {wajib} harus ada: {nama_pola:?}");
    }
    let tetap = pola.as_array().unwrap().iter().find(|p| p["tipe"] == "TETAP").unwrap();
    let tetap_id = tetap["id"].as_i64().unwrap();
    assert_eq!(tetap["jam_masuk"], "08:00");
    assert_eq!(tetap["jam_keluar"], "17:00");
    assert_eq!(tetap["hari_kerja"], "1,2,3,4,5");
    let malam_id = pola.as_array().unwrap().iter().find(|p| p["nama"] == "Shift Malam").unwrap()["id"].as_i64().unwrap();

    // Peran Karyawan tidak boleh menulis pola/roster -> 403. Manajer boleh.
    let (s, v) = req(&app, Method::POST, "/api/jam-kerja", Some(&kary), Some(json!({
        "nama": "Shift Penyusup", "tipe": "SHIFT", "jam_masuk": "09:00", "jam_keluar": "18:00" }))).await;
    assert_eq!(s, StatusCode::FORBIDDEN, "{v}");
    assert_format_error(&v);

    // Validasi pola: nama duplikat 409, jam sama 400, format jam buruk 400, tipe ngawur 400.
    let (s, v) = req(&app, Method::POST, "/api/jam-kerja", Some(&admin), Some(json!({
        "nama": "Shift Pagi", "tipe": "SHIFT", "jam_masuk": "07:00", "jam_keluar": "15:00" }))).await;
    assert_eq!(s, StatusCode::CONFLICT, "{v}");
    assert_eq!(v["error"]["code"], "CONFLICT");
    let (s, v) = req(&app, Method::POST, "/api/jam-kerja", Some(&admin), Some(json!({
        "nama": "Shift Diam", "tipe": "SHIFT", "jam_masuk": "09:00", "jam_keluar": "09:00" }))).await;
    assert_eq!(s, StatusCode::BAD_REQUEST, "{v}");
    let (s, v) = req(&app, Method::POST, "/api/jam-kerja", Some(&admin), Some(json!({
        "nama": "Shift Rusak", "tipe": "SHIFT", "jam_masuk": "25:99", "jam_keluar": "18:00" }))).await;
    assert_eq!(s, StatusCode::BAD_REQUEST, "{v}");
    let (s, v) = req(&app, Method::POST, "/api/jam-kerja", Some(&admin), Some(json!({
        "nama": "Shift Bebas", "tipe": "BEBAS", "jam_masuk": "09:00", "jam_keluar": "18:00" }))).await;
    assert_eq!(s, StatusCode::BAD_REQUEST, "{v}");

    // Manajer membuat Shift Senja (17:00-23:00, toleransi 5).
    let (s, v) = req(&app, Method::POST, "/api/jam-kerja", Some(&manajer), Some(json!({
        "nama": "Shift Senja", "tipe": "SHIFT", "jam_masuk": "17:00", "jam_keluar": "23:00",
        "lintas_hari": false, "toleransi_menit": 5 }))).await;
    assert_eq!(s, StatusCode::OK, "{v}");
    let senja_id = v["id"].as_i64().unwrap();

    // Karyawan uji jadwal.
    let (s, v) = req(&app, Method::POST, "/api/karyawan", Some(&admin), Some(json!({
        "nama": "Jadwal Orang", "email": "jadwal.orang@karsa.id", "telepon": "0812",
        "divisi": "Produksi", "jabatan": "Operator", "status": "Aktif",
        "tanggal_masuk": "2024-01-10", "gaji_pokok": 6000000 }))).await;
    assert_eq!(s, StatusCode::OK, "{v}");
    let kid = v["id"].as_i64().unwrap();

    // Roster: karyawan tak ada -> 404; pola tak ada -> 404; pola TETAP -> 400.
    let (s, v) = req(&app, Method::POST, "/api/roster", Some(&admin), Some(json!({
        "karyawan_id": 999999, "tanggal": today, "jam_kerja_id": malam_id }))).await;
    assert_eq!(s, StatusCode::NOT_FOUND, "{v}");
    assert_format_error(&v);
    let (s, v) = req(&app, Method::POST, "/api/roster", Some(&admin), Some(json!({
        "karyawan_id": kid, "tanggal": today, "jam_kerja_id": 999999 }))).await;
    assert_eq!(s, StatusCode::NOT_FOUND, "{v}");
    let (s, v) = req(&app, Method::POST, "/api/roster", Some(&admin), Some(json!({
        "karyawan_id": kid, "tanggal": today, "jam_kerja_id": tetap_id }))).await;
    assert_eq!(s, StatusCode::BAD_REQUEST, "{v}");

    // Pasang roster Shift Malam untuk hari ini -> 200.
    let (s, v) = req(&app, Method::POST, "/api/roster", Some(&admin), Some(json!({
        "karyawan_id": kid, "tanggal": today, "jam_kerja_id": malam_id }))).await;
    assert_eq!(s, StatusCode::OK, "{v}");
    assert_eq!(v["jam_kerja_nama"], "Shift Malam");
    // Upsert: pasangan yang sama diganti ke Shift Senja, tetap SATU baris.
    let (s, v) = req(&app, Method::POST, "/api/roster", Some(&admin), Some(json!({
        "karyawan_id": kid, "tanggal": today, "jam_kerja_id": senja_id }))).await;
    assert_eq!(s, StatusCode::OK, "{v}");
    assert_eq!(v["jam_kerja_nama"], "Shift Senja");
    let roster_id = v["id"].as_i64().unwrap();
    let (s, rows) = req(&app, Method::GET, &format!("/api/roster?karyawan_id={kid}"), Some(&admin), None).await;
    assert_eq!(s, StatusCode::OK);
    let baris_hari_ini: Vec<_> = rows.as_array().unwrap().iter().filter(|r| r["tanggal"] == today).collect();
    assert_eq!(baris_hari_ini.len(), 1, "satu karyawan satu jadwal per tanggal");
    // Kembalikan ke Shift Malam untuk uji check-in.
    let (s, _) = req(&app, Method::POST, "/api/roster", Some(&admin), Some(json!({
        "karyawan_id": kid, "tanggal": today, "jam_kerja_id": malam_id }))).await;
    assert_eq!(s, StatusCode::OK);

    // Roster contoh seed terlihat: ada roster hari ini untuk karyawan seed.
    let (s, rows) = req(&app, Method::GET, &format!("/api/roster?dari={today}&sampai={today}"), Some(&admin), None).await;
    assert_eq!(s, StatusCode::OK, "{rows}");
    assert!(rows.as_array().unwrap().len() >= 3, "roster contoh seed harus ada: {rows}");

    // Check-in: roster Shift Malam MENGALAHKAN pola tetap -> snapshot-nya Malam.
    let (s, ci) = req(&app, Method::POST, "/api/absensi/checkin", Some(&admin), Some(json!({ "karyawan_id": kid }))).await;
    assert_eq!(s, StatusCode::OK, "{ci}");
    assert_eq!(ci["jadwal_nama"], "Shift Malam");
    assert_eq!(ci["jadwal_masuk"], "23:00");
    assert_eq!(ci["jadwal_keluar"], "07:00");

    // Pola TETAP diubah jam masuknya -> snapshot riwayat TIDAK berubah.
    let (s, v) = req(&app, Method::PUT, &format!("/api/jam-kerja/{tetap_id}"), Some(&admin), Some(json!({
        "nama": "Tetap (Senin-Jumat)", "tipe": "TETAP", "jam_masuk": "09:30", "jam_keluar": "17:00",
        "lintas_hari": false, "toleransi_menit": 0, "hari_kerja": "1,2,3,4,5" }))).await;
    assert_eq!(s, StatusCode::OK, "{v}");
    let (s, rows) = req(&app, Method::GET, &format!("/api/absensi?karyawan_id={kid}"), Some(&admin), None).await;
    assert_eq!(s, StatusCode::OK);
    let row = rows.as_array().unwrap().iter().find(|r| r["tanggal"] == today).unwrap();
    assert_eq!(row["jadwal_nama"], "Shift Malam");
    assert_eq!(row["jadwal_masuk"], "23:00");

    // Karyawan kedua TANPA roster mengikuti pola TETAP yang baru (snapshot 09:30).
    let (s, v) = req(&app, Method::POST, "/api/karyawan", Some(&admin), Some(json!({
        "nama": "Tetap Orang", "email": "tetap.orang@karsa.id", "telepon": "0812",
        "divisi": "Keuangan", "jabatan": "Staff", "status": "Aktif",
        "tanggal_masuk": "2024-03-01", "gaji_pokok": 7000000 }))).await;
    assert_eq!(s, StatusCode::OK, "{v}");
    let kid2 = v["id"].as_i64().unwrap();
    let (s, ci) = req(&app, Method::POST, "/api/absensi/checkin", Some(&admin), Some(json!({ "karyawan_id": kid2 }))).await;
    assert_eq!(s, StatusCode::OK, "{ci}");
    assert_eq!(ci["jadwal_nama"], "Tetap (Senin-Jumat)");
    assert_eq!(ci["jadwal_masuk"], "09:30");

    // Pola tetap dikembalikan ke 08:00 -> snapshot kid2 TETAP 09:30 (riwayat tak berubah).
    let (s, _) = req(&app, Method::PUT, &format!("/api/jam-kerja/{tetap_id}"), Some(&admin), Some(json!({
        "nama": "Tetap (Senin-Jumat)", "tipe": "TETAP", "jam_masuk": "08:00", "jam_keluar": "17:00",
        "lintas_hari": false, "toleransi_menit": 0, "hari_kerja": "1,2,3,4,5" }))).await;
    assert_eq!(s, StatusCode::OK);
    let (s, rows) = req(&app, Method::GET, &format!("/api/absensi?karyawan_id={kid2}"), Some(&admin), None).await;
    assert_eq!(s, StatusCode::OK);
    let row = rows.as_array().unwrap().iter().find(|r| r["tanggal"] == today).unwrap();
    assert_eq!(row["jadwal_masuk"], "09:30", "snapshot riwayat tidak boleh ikut berubah");

    // Shift dinonaktifkan -> tidak bisa dipasang ke roster baru (400).
    let (s, v) = req(&app, Method::PUT, &format!("/api/jam-kerja/{senja_id}/status"), Some(&admin), Some(json!({ "aktif": false }))).await;
    assert_eq!(s, StatusCode::OK, "{v}");
    assert_eq!(v["aktif"], false);
    let (s, v) = req(&app, Method::POST, "/api/roster", Some(&admin), Some(json!({
        "karyawan_id": kid2, "tanggal": today, "jam_kerja_id": senja_id }))).await;
    assert_eq!(s, StatusCode::BAD_REQUEST, "{v}");
    assert_format_error(&v);

    // Roster boleh dihapus (jadwal ke depan); menghapus lagi -> 404.
    let (s, v) = req(&app, Method::DELETE, &format!("/api/roster/{roster_id}"), Some(&admin), None).await;
    assert_eq!(s, StatusCode::OK, "{v}");
    let (s, v) = req(&app, Method::DELETE, &format!("/api/roster/{roster_id}"), Some(&admin), None).await;
    assert_eq!(s, StatusCode::NOT_FOUND, "{v}");
    assert_format_error(&v);
}

/// Bangun body multipart manual (field teks "kategori" + field berkas
/// "file") dan kirim; mengembalikan (status, JSON respons).
async fn unggah_dok(app: &Router, uri: &str, token: Option<&str>, kategori: &str, filename: &str, bytes: &[u8]) -> (StatusCode, Value) {
    let boundary = "----karsatestboundary1234";
    let mut body: Vec<u8> = Vec::new();
    body.extend_from_slice(format!("--{boundary}\r\nContent-Disposition: form-data; name=\"kategori\"\r\n\r\n{kategori}\r\n").as_bytes());
    body.extend_from_slice(format!("--{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"{filename}\"\r\nContent-Type: application/octet-stream\r\n\r\n").as_bytes());
    body.extend_from_slice(bytes);
    body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());
    let mut b = Request::builder().method(Method::POST).uri(uri);
    if let Some(t) = token { b = b.header(header::AUTHORIZATION, format!("Bearer {t}")); }
    let req = b.header(header::CONTENT_TYPE, format!("multipart/form-data; boundary={boundary}")).body(Body::from(body)).unwrap();
    let resp = app.clone().oneshot(req).await.unwrap();
    let status = resp.status();
    let raw = axum::body::to_bytes(resp.into_body(), usize::MAX).await.unwrap();
    (status, serde_json::from_slice(&raw).unwrap_or(Value::Null))
}

/// Unduh berkas mentah: (status, byte body, content-type).
async fn req_unduh(app: &Router, uri: &str, token: Option<&str>) -> (StatusCode, Vec<u8>, Option<String>) {
    let mut b = Request::builder().method(Method::GET).uri(uri);
    if let Some(t) = token { b = b.header(header::AUTHORIZATION, format!("Bearer {t}")); }
    let req = b.body(Body::empty()).unwrap();
    let resp = app.clone().oneshot(req).await.unwrap();
    let status = resp.status();
    let ctype = resp.headers().get(header::CONTENT_TYPE).and_then(|v| v.to_str().ok()).map(|s| s.to_string());
    let raw = axum::body::to_bytes(resp.into_body(), usize::MAX).await.unwrap();
    (status, raw.to_vec(), ctype)
}

#[tokio::test]
async fn dokumen_upload_unduh_arsip() {
    let app = test_app("dokumen").await;
    let admin = token(&app, "admin@karsa.id", "admin123").await;
    let manajer = token(&app, "manajer@karsa.id", "manajer123").await;
    let kary = token(&app, "karyawan@karsa.id", "karyawan123").await;

    let (s, list) = req(&app, Method::GET, "/api/karyawan?search=Dewi", Some(&admin), None).await;
    assert_eq!(s, StatusCode::OK);
    let kid = list[0]["id"].as_i64().unwrap();

    // Unggah PDF asli oleh Admin -> 200, metadata benar, TANPA nama_simpan.
    let pdf: &[u8] = b"%PDF-1.4\n% berkas ktp uji karsa\n%%EOF";
    let (s, v) = unggah_dok(&app, &format!("/api/karyawan/{kid}/dokumen"), Some(&admin), "KTP", "ktp.pdf", pdf).await;
    assert_eq!(s, StatusCode::OK, "{v}");
    assert_eq!(v["pemilik_tipe"], "KARYAWAN");
    assert_eq!(v["pemilik_id"], kid);
    assert_eq!(v["kategori"], "KTP");
    assert_eq!(v["nama_asli"], "ktp.pdf");
    assert_eq!(v["mime"], "application/pdf");
    assert_eq!(v["ukuran"], pdf.len() as i64);
    assert_eq!(v["diupload_oleh"], "Rani Kusuma");
    assert_eq!(v["aktif"], true);
    assert!(!v.to_string().contains("nama_simpan"), "respons tidak boleh memuat nama_simpan: {v}");
    let did = v["id"].as_i64().unwrap();

    // Daftar memuatnya.
    let (s, rows) = req(&app, Method::GET, &format!("/api/karyawan/{kid}/dokumen"), Some(&admin), None).await;
    assert_eq!(s, StatusCode::OK, "{rows}");
    assert!(rows.as_array().unwrap().iter().any(|r| r["id"].as_i64() == Some(did)));

    // Unduh -> byte identik + content-type dari metadata.
    let (s, raw, ctype) = req_unduh(&app, &format!("/api/dokumen/{did}/unduh"), Some(&admin)).await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(raw, pdf);
    assert_eq!(ctype.as_deref(), Some("application/pdf"));

    // Unggah oleh peran Karyawan ke route karyawan -> 403 format tunggal.
    let (s, v) = unggah_dok(&app, &format!("/api/karyawan/{kid}/dokumen"), Some(&kary), "KTP", "ktp2.pdf", pdf).await;
    assert_eq!(s, StatusCode::FORBIDDEN, "{v}");
    assert_format_error(&v);

    // PDF palsu (teks biasa bernama .pdf) -> 415 dari magic bytes.
    let (s, v) = unggah_dok(&app, &format!("/api/karyawan/{kid}/dokumen"), Some(&admin), "KTP", "palsu.pdf", b"ini teks biasa, bukan pdf").await;
    assert_eq!(s, StatusCode::UNSUPPORTED_MEDIA_TYPE, "{v}");
    assert_eq!(v["error"]["code"], "UNSUPPORTED_MEDIA_TYPE");

    // DOCX (PK zip) untuk karyawan -> 415 (hanya kandidat yang boleh).
    let mut docx: Vec<u8> = b"PK\x03\x04".to_vec();
    docx.extend_from_slice(b"isi-zip-docx-uji");
    let (s, _) = unggah_dok(&app, &format!("/api/karyawan/{kid}/dokumen"), Some(&admin), "CV", "cv.docx", &docx).await;
    assert_eq!(s, StatusCode::UNSUPPORTED_MEDIA_TYPE);

    // Ukuran > 5 MB -> 413.
    let mut besar: Vec<u8> = b"%PDF-1.4\n".to_vec();
    besar.resize(5 * 1024 * 1024 + 16, b'a');
    let (s, v) = unggah_dok(&app, &format!("/api/karyawan/{kid}/dokumen"), Some(&admin), "KTP", "besar.pdf", &besar).await;
    assert_eq!(s, StatusCode::PAYLOAD_TOO_LARGE, "{v}");
    assert_eq!(v["error"]["code"], "PAYLOAD_TOO_LARGE");

    // Kategori ngawur -> 400; pemilik tidak ada -> 404.
    let (s, v) = unggah_dok(&app, &format!("/api/karyawan/{kid}/dokumen"), Some(&admin), "Ngawur", "ktp.pdf", pdf).await;
    assert_eq!(s, StatusCode::BAD_REQUEST, "{v}");
    assert_format_error(&v);
    let (s, v) = unggah_dok(&app, "/api/karyawan/999999/dokumen", Some(&admin), "KTP", "ktp.pdf", pdf).await;
    assert_eq!(s, StatusCode::NOT_FOUND, "{v}");
    assert_format_error(&v);

    // Arsip oleh Manajer -> 403; oleh Admin -> 200 aktif=false.
    let (s, v) = req(&app, Method::DELETE, &format!("/api/dokumen/{did}"), Some(&manajer), None).await;
    assert_eq!(s, StatusCode::FORBIDDEN, "{v}");
    let (s, v) = req(&app, Method::DELETE, &format!("/api/dokumen/{did}"), Some(&admin), None).await;
    assert_eq!(s, StatusCode::OK, "{v}");
    assert_eq!(v["aktif"], false);

    // Daftar aktif kosong lagi; unduh oleh Manajer -> 404 (arsip hanya
    // terlihat Admin HR); unduh oleh Admin tetap bisa & identik.
    let (s, rows) = req(&app, Method::GET, &format!("/api/karyawan/{kid}/dokumen"), Some(&admin), None).await;
    assert_eq!(s, StatusCode::OK);
    assert!(!rows.as_array().unwrap().iter().any(|r| r["id"].as_i64() == Some(did)), "dokumen arsip tidak boleh tampil di daftar aktif");
    let (s, _, _) = req_unduh(&app, &format!("/api/dokumen/{did}/unduh"), Some(&manajer)).await;
    assert_eq!(s, StatusCode::NOT_FOUND);
    let (s, raw, _) = req_unduh(&app, &format!("/api/dokumen/{did}/unduh"), Some(&admin)).await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(raw, pdf);

    // Pulihkan oleh Admin -> 200; pulihkan lagi -> 409; unduh Manajer pulih.
    let (s, v) = req(&app, Method::PUT, &format!("/api/dokumen/{did}/pulihkan"), Some(&admin), None).await;
    assert_eq!(s, StatusCode::OK, "{v}");
    assert_eq!(v["aktif"], true);
    let (s, v) = req(&app, Method::PUT, &format!("/api/dokumen/{did}/pulihkan"), Some(&admin), None).await;
    assert_eq!(s, StatusCode::CONFLICT, "{v}");
    assert_format_error(&v);
    let (s, raw, _) = req_unduh(&app, &format!("/api/dokumen/{did}/unduh"), Some(&manajer)).await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(raw, pdf);
}

#[tokio::test]
async fn cuti_sakit_wajib_lampiran() {
    let app = test_app("cutisakit").await;
    let admin = token(&app, "admin@karsa.id", "admin123").await;
    let kary = token(&app, "karyawan@karsa.id", "karyawan123").await;

    let (s, v) = req(&app, Method::POST, "/api/karyawan", Some(&admin), Some(json!({
        "nama": "Sakit Orang", "email": "sakit.orang@karsa.id", "telepon": "0812",
        "divisi": "Produksi", "jabatan": "Operator", "status": "Aktif",
        "tanggal_masuk": "2024-01-10", "gaji_pokok": 6000000 }))).await;
    assert_eq!(s, StatusCode::OK, "{v}");
    let kid = v["id"].as_i64().unwrap();

    // Cuti Sakit 3 hari (durasi inklusif) diajukan.
    let (s, c) = req(&app, Method::POST, "/api/cuti", Some(&admin), Some(json!({
        "karyawan_id": kid, "jenis": "Sakit", "tanggal_mulai": "2027-03-01",
        "tanggal_selesai": "2027-03-03", "alasan": "Demam tinggi" }))).await;
    assert_eq!(s, StatusCode::OK, "{c}");
    let cid = c["id"].as_i64().unwrap();

    // Tanpa lampiran: persetujuan -> 400 dengan pesan beralasan.
    let (s, v) = req(&app, Method::PUT, &format!("/api/cuti/{cid}/status"), Some(&admin), Some(json!({ "status": "Disetujui" }))).await;
    assert_eq!(s, StatusCode::BAD_REQUEST, "{v}");
    assert!(v["error"]["message"].as_str().unwrap().contains("Surat Dokter"), "{v}");

    // Unggah lampiran Surat Dokter (PDF) — boleh peran login mana pun.
    let pdf: &[u8] = b"%PDF-1.4\n% surat dokter uji\n%%EOF";
    let (s, v) = unggah_dok(&app, &format!("/api/cuti/{cid}/dokumen"), Some(&kary), "Surat Dokter", "dokter.pdf", pdf).await;
    assert_eq!(s, StatusCode::OK, "{v}");
    assert_eq!(v["pemilik_tipe"], "CUTI");

    // Kini persetujuan berhasil.
    let (s, v) = req(&app, Method::PUT, &format!("/api/cuti/{cid}/status"), Some(&admin), Some(json!({ "status": "Disetujui" }))).await;
    assert_eq!(s, StatusCode::OK, "{v}");
    assert_eq!(v["status"], "Disetujui");

    // Cuti Sakit 1 hari TANPA lampiran -> boleh disetujui (aturan > 1 hari).
    let (s, c) = req(&app, Method::POST, "/api/cuti", Some(&admin), Some(json!({
        "karyawan_id": kid, "jenis": "Sakit", "tanggal_mulai": "2027-04-05",
        "tanggal_selesai": "2027-04-05", "alasan": "Pusing sehari" }))).await;
    assert_eq!(s, StatusCode::OK, "{c}");
    let cid1 = c["id"].as_i64().unwrap();
    let (s, v) = req(&app, Method::PUT, &format!("/api/cuti/{cid1}/status"), Some(&admin), Some(json!({ "status": "Disetujui" }))).await;
    assert_eq!(s, StatusCode::OK, "{v}");
    assert_eq!(v["status"], "Disetujui");
}

#[tokio::test]
async fn matriks_negatif() {
    let app = test_app("matriks").await;
    let admin = token(&app, "admin@karsa.id", "admin123").await;

    // Id path bukan bilangan -> 400 format tunggal (BUKAN teks Axum).
    let (s, v) = req(&app, Method::GET, "/api/karyawan/abc", Some(&admin), None).await;
    assert_eq!(s, StatusCode::BAD_REQUEST, "{v}");
    assert!(v.to_string().contains("\"code\":\"VALIDATION_ERROR\""), "{v}");
    assert_format_error(&v);
    // Id 0 & negatif -> 400.
    for uri in ["/api/karyawan/0", "/api/karyawan/-5"] {
        let (s, v) = req(&app, Method::GET, uri, Some(&admin), None).await;
        assert_eq!(s, StatusCode::BAD_REQUEST, "{uri}: {v}");
        assert_format_error(&v);
    }
    // Id sah tapi tidak ada -> 404 format sama, TANPA bocoran internal.
    let (s, v) = req(&app, Method::GET, "/api/karyawan/999999", Some(&admin), None).await;
    assert_eq!(s, StatusCode::NOT_FOUND, "{v}");
    assert_format_error(&v);
    let mentah = v.to_string();
    for bocor in ["DbErr", "sqlx", "SELECT", "sqlite", "mysql"] {
        assert!(!mentah.contains(bocor), "respons error tidak boleh memuat '{bocor}': {mentah}");
    }

    // Query GET tervalidasi.
    let (s, v) = req(&app, Method::GET, "/api/karyawan?status=Ngawur", Some(&admin), None).await;
    assert_eq!(s, StatusCode::BAD_REQUEST, "{v}");
    assert_format_error(&v);
    let (s, v) = req(&app, Method::GET, "/api/absensi?tanggal=2026-13-40", Some(&admin), None).await;
    assert_eq!(s, StatusCode::BAD_REQUEST, "{v}");
    assert_format_error(&v);
    let (s, v) = req(&app, Method::GET, "/api/payroll?periode=2099-13", Some(&admin), None).await;
    assert_eq!(s, StatusCode::BAD_REQUEST, "{v}");
    let (s, v) = req(&app, Method::GET, "/api/cuti?status=Ngawur", Some(&admin), None).await;
    assert_eq!(s, StatusCode::BAD_REQUEST, "{v}");
    let (s, v) = req(&app, Method::GET, "/api/roster?dari=2027-02-01&sampai=2027-01-01", Some(&admin), None).await;
    assert_eq!(s, StatusCode::BAD_REQUEST, "{v}");

    // Body JSON rusak -> 400 format tunggal.
    let (s, v) = req_raw(&app, Method::POST, "/api/karyawan", Some(&admin), "{").await;
    assert_eq!(s, StatusCode::BAD_REQUEST, "{v}");
    assert_format_error(&v);

    // Tanpa token -> 401 format tunggal.
    let (s, v) = req(&app, Method::PUT, "/api/karyawan/1/status", None, Some(json!({ "status": "Nonaktif" }))).await;
    assert_eq!(s, StatusCode::UNAUTHORIZED, "{v}");
    assert_format_error(&v);
    assert_eq!(v["error"]["code"], "UNAUTHORIZED");

    // DELETE dokumen dua kali: pertama 200, kedua 409 CONFLICT.
    let (s, list) = req(&app, Method::GET, "/api/karyawan?search=Dewi", Some(&admin), None).await;
    assert_eq!(s, StatusCode::OK);
    let kid = list[0]["id"].as_i64().unwrap();
    let pdf: &[u8] = b"%PDF-1.4\n% dokumen matriks\n%%EOF";
    let (s, d) = unggah_dok(&app, &format!("/api/karyawan/{kid}/dokumen"), Some(&admin), "NPWP", "npwp.pdf", pdf).await;
    assert_eq!(s, StatusCode::OK, "{d}");
    let did = d["id"].as_i64().unwrap();
    let (s, _) = req(&app, Method::DELETE, &format!("/api/dokumen/{did}"), Some(&admin), None).await;
    assert_eq!(s, StatusCode::OK);
    let (s, v) = req(&app, Method::DELETE, &format!("/api/dokumen/{did}"), Some(&admin), None).await;
    assert_eq!(s, StatusCode::CONFLICT, "{v}");
    assert_eq!(v["error"]["code"], "CONFLICT");
    assert_format_error(&v);
}

#[tokio::test]
async fn celah_format_error_upload_besar_dan_query_non_numerik() {
    let app = test_app("celaherror").await;
    let admin = token(&app, "admin@karsa.id", "admin123").await;

    let (s, list) = req(&app, Method::GET, "/api/karyawan?search=Dewi", Some(&admin), None).await;
    assert_eq!(s, StatusCode::OK);
    let kid = list[0]["id"].as_i64().unwrap();

    // (a) Berkas 7 MB (> batas berkas 5 MB DAN > bekas DefaultBodyLimit
    // 6 MB): DefaultBodyLimit route upload kini dinonaktifkan, handler
    // membaca streaming dan berhenti sendiri → 413 format TUNGGAL
    // (ter-parse sebagai JSON error, bukan teks bawaan framework).
    let mut tujuh: Vec<u8> = b"%PDF-1.4\n".to_vec();
    tujuh.resize(7 * 1024 * 1024, b'b');
    let (s, v) = unggah_dok(&app, &format!("/api/karyawan/{kid}/dokumen"), Some(&admin), "KTP", "tujuh.pdf", &tujuh).await;
    assert_eq!(s, StatusCode::PAYLOAD_TOO_LARGE, "{v}");
    assert_eq!(v["error"]["code"], "PAYLOAD_TOO_LARGE");
    assert_format_error(&v);

    // Regresi (c1): unggah PDF sah tetap 200.
    let pdf: &[u8] = b"%PDF-1.4\n% berkas sah celah error\n%%EOF";
    let (s, v) = unggah_dok(&app, &format!("/api/karyawan/{kid}/dokumen"), Some(&admin), "KTP", "sah.pdf", pdf).await;
    assert_eq!(s, StatusCode::OK, "{v}");

    // (b) Query parameter numerik diisi teks → 400 format TUNGGAL lewat
    // ValidQuery (bukan teks penolakan Query bawaan Axum). Dua endpoint
    // nyata yang memakai field angka: absensi & kandidat & roster.
    let (s, v) = req(&app, Method::GET, "/api/absensi?karyawan_id=abc", Some(&admin), None).await;
    assert_eq!(s, StatusCode::BAD_REQUEST, "{v}");
    assert_eq!(v["error"]["code"], "VALIDATION_ERROR");
    assert_format_error(&v);
    let (s, v) = req(&app, Method::GET, "/api/kandidat?lowongan_id=abc", Some(&admin), None).await;
    assert_eq!(s, StatusCode::BAD_REQUEST, "{v}");
    assert_format_error(&v);
    let (s, v) = req(&app, Method::GET, "/api/roster?karyawan_id=xyz", Some(&admin), None).await;
    assert_eq!(s, StatusCode::BAD_REQUEST, "{v}");
    assert_format_error(&v);

    // Regresi (c2): query sah tetap 200.
    let (s, rows) = req(&app, Method::GET, &format!("/api/absensi?karyawan_id={kid}"), Some(&admin), None).await;
    assert_eq!(s, StatusCode::OK, "{rows}");
    let (s, rows) = req(&app, Method::GET, "/api/kandidat?lowongan_id=1", Some(&admin), None).await;
    assert_eq!(s, StatusCode::OK, "{rows}");
}

#[tokio::test]
async fn perjalanan_dinas_alur_dan_absensi() {
    let app = test_app("perjalanan").await;
    let admin = token(&app, "admin@karsa.id", "admin123").await;
    let kary = token(&app, "karyawan@karsa.id", "karyawan123").await;

    // Karyawan uji baru (tanpa baris absensi seed sama sekali).
    let (s, v) = req(&app, Method::POST, "/api/karyawan", Some(&admin), Some(json!({
        "nama": "Dinas Orang", "email": "dinas.orang@karsa.id", "telepon": "0812",
        "divisi": "Operasional", "jabatan": "Staff Logistik", "status": "Aktif",
        "tanggal_masuk": "2024-02-01", "gaji_pokok": 7000000 }))).await;
    assert_eq!(s, StatusCode::OK, "{v}");
    let kid = v["id"].as_i64().unwrap();

    // Buat pengajuan 3 hari: total dihitung SERVER =
    // 500_000 + 900_000 + 200_000 x 3 = 2_000_000; snapshot terisi.
    let (s, p) = req(&app, Method::POST, "/api/perjalanan", Some(&kary), Some(json!({
        "karyawan_id": kid, "tujuan": "Surabaya", "keperluan": "Audit gudang cabang",
        "tanggal_berangkat": "2027-05-10", "tanggal_kembali": "2027-05-12",
        "biaya_transport": 500000, "biaya_penginapan": 900000, "uang_harian": 200000 }))).await;
    assert_eq!(s, StatusCode::OK, "{p}");
    // Karyawan baru tanpa atasan -> langsung tingkat HR.
    assert_eq!(p["status"], "MENUNGGU_HR");
    assert_eq!(p["status_label"], "Menunggu HR");
    assert_eq!(p["jumlah_hari"], 3);
    assert_eq!(p["total_biaya"], 2000000);
    assert_eq!(p["karyawan_nama"], "Dinas Orang");
    assert_eq!(p["divisi"], "Operasional");
    assert_eq!(p["jabatan"], "Staff Logistik");
    let pid = p["id"].as_i64().unwrap();

    // GET satu pengajuan.
    let (s, v) = req(&app, Method::GET, &format!("/api/perjalanan/{pid}"), Some(&admin), None).await;
    assert_eq!(s, StatusCode::OK, "{v}");
    assert_eq!(v["tujuan"], "Surabaya");

    // Filter list: status & karyawan & rentang tanggal.
    let (s, rows) = req(&app, Method::GET, &format!("/api/perjalanan?status=MENUNGGU_HR&karyawan_id={kid}"), Some(&admin), None).await;
    assert_eq!(s, StatusCode::OK, "{rows}");
    assert!(rows.as_array().unwrap().iter().any(|r| r["id"].as_i64() == Some(pid)));
    let (s, rows) = req(&app, Method::GET, "/api/perjalanan?dari=2027-05-01&sampai=2027-05-31", Some(&admin), None).await;
    assert_eq!(s, StatusCode::OK);
    assert!(rows.as_array().unwrap().iter().any(|r| r["id"].as_i64() == Some(pid)));
    let (s, rows) = req(&app, Method::GET, "/api/perjalanan?dari=2027-06-01&sampai=2027-06-30", Some(&admin), None).await;
    assert_eq!(s, StatusCode::OK);
    assert!(!rows.as_array().unwrap().iter().any(|r| r["id"].as_i64() == Some(pid)));

    // Peran Karyawan menyetujui -> 403 format tunggal.
    let (s, v) = req(&app, Method::PUT, &format!("/api/perjalanan/{pid}/status"), Some(&kary), Some(json!({ "status": "Disetujui" }))).await;
    assert_eq!(s, StatusCode::FORBIDDEN, "{v}");
    assert_format_error(&v);

    // Admin menyetujui -> baris absensi "Dinas" muncul untuk 3 tanggal
    // dengan penanda pengajuan ini; belum ada baris lain untuknya.
    let (s, v) = req(&app, Method::PUT, &format!("/api/perjalanan/{pid}/status"), Some(&admin), Some(json!({ "status": "Disetujui" }))).await;
    assert_eq!(s, StatusCode::OK, "{v}");
    assert_eq!(v["status"], "Disetujui");
    let (s, rows) = req(&app, Method::GET, &format!("/api/absensi?karyawan_id={kid}"), Some(&admin), None).await;
    assert_eq!(s, StatusCode::OK, "{rows}");
    let dinas: Vec<&Value> = rows.as_array().unwrap().iter().filter(|r| r["status"] == "Dinas").collect();
    assert_eq!(dinas.len(), 3, "{rows}");
    let tanggal: Vec<&str> = dinas.iter().map(|r| r["tanggal"].as_str().unwrap()).collect();
    assert_eq!(tanggal, ["2027-05-10", "2027-05-11", "2027-05-12"]);
    assert!(dinas.iter().all(|r| r["keterangan"].as_str() == Some(&format!("Perjalanan dinas #{pid}"))), "{rows}");
    assert!(dinas.iter().all(|r| r["jam_masuk"].is_null()));

    // Rekap absensi mengenali status Dinas; dasbor tidak error dan
    // grafik membawa kolom dinas.
    let (s, rekap) = req(&app, Method::GET, "/api/absensi/rekap", Some(&admin), None).await;
    assert_eq!(s, StatusCode::OK, "{rekap}");
    assert!(rekap.as_array().unwrap().iter().any(|r| r["status"] == "Dinas"), "{rekap}");
    let (s, dash) = req(&app, Method::GET, "/api/dashboard", Some(&admin), None).await;
    assert_eq!(s, StatusCode::OK, "{dash}");
    assert!(dash["grafik_kehadiran"][0].get("dinas").is_some(), "{dash}");

    // Persetujuan kedua yang tumpang tindih TIDAK menduplikasi baris
    // dan TIDAK menimpa baris Dinas pengajuan pertama.
    let (s, p2) = req(&app, Method::POST, "/api/perjalanan", Some(&admin), Some(json!({
        "karyawan_id": kid, "tujuan": "Bandung", "keperluan": "Pelatihan",
        "tanggal_berangkat": "2027-05-11", "tanggal_kembali": "2027-05-13",
        "biaya_transport": 0, "biaya_penginapan": 0, "uang_harian": 100000 }))).await;
    assert_eq!(s, StatusCode::OK, "{p2}");
    let pid2 = p2["id"].as_i64().unwrap();
    let (s, _) = req(&app, Method::PUT, &format!("/api/perjalanan/{pid2}/status"), Some(&admin), Some(json!({ "status": "Disetujui" }))).await;
    assert_eq!(s, StatusCode::OK);
    let (s, rows) = req(&app, Method::GET, &format!("/api/absensi?karyawan_id={kid}"), Some(&admin), None).await;
    assert_eq!(s, StatusCode::OK);
    let semua = rows.as_array().unwrap();
    assert_eq!(semua.len(), 4, "{rows}"); // 10,11,12 dari #1 + 13 dari #2
    let baris13 = semua.iter().find(|r| r["tanggal"] == "2027-05-13").unwrap();
    assert_eq!(baris13["keterangan"], format!("Perjalanan dinas #{pid2}"));

    // PERUBAHAN ALUR (Bab 7): status akhir BERSIFAT FINAL — pengajuan
    // yang sudah Disetujui tidak bisa diubah lagi lewat API (dulu
    // boleh bolak-balik). Mencoba menolak/menyetujui ulang -> 400 dan
    // baris absensi Dinas tidak berubah sama sekali.
    let (s, v) = req(&app, Method::PUT, &format!("/api/perjalanan/{pid}/status"), Some(&admin), Some(json!({ "status": "Ditolak" }))).await;
    assert_eq!(s, StatusCode::BAD_REQUEST, "{v}");
    assert_format_error(&v);
    let (s, _) = req(&app, Method::PUT, &format!("/api/perjalanan/{pid}/status"), Some(&admin), Some(json!({ "status": "Disetujui" }))).await;
    assert_eq!(s, StatusCode::BAD_REQUEST);
    let (s, rows) = req(&app, Method::GET, &format!("/api/absensi?karyawan_id={kid}"), Some(&admin), None).await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(rows.as_array().unwrap().len(), 4, "{rows}");

    // Baris absensi yang SUDAH ADA tidak ditimpa: Dewi (akun karyawan)
    // punya baris seed untuk hari ini; perjalanan yang disetujui
    // mencakup hari ini tidak mengubah status baris itu.
    let (s, list) = req(&app, Method::GET, "/api/karyawan?search=Dewi", Some(&admin), None).await;
    assert_eq!(s, StatusCode::OK);
    let dewi = list[0]["id"].as_i64().unwrap();
    let (s, rows) = req(&app, Method::GET, &format!("/api/absensi?karyawan_id={dewi}"), Some(&admin), None).await;
    assert_eq!(s, StatusCode::OK);
    let hari_ini = rows.as_array().unwrap().last().unwrap().clone();
    let tgl_ini = hari_ini["tanggal"].as_str().unwrap().to_string();
    let status_awal = hari_ini["status"].as_str().unwrap().to_string();
    let (s, p3) = req(&app, Method::POST, "/api/perjalanan", Some(&admin), Some(json!({
        "karyawan_id": dewi, "tujuan": "Jakarta", "keperluan": "Rapat klien",
        "tanggal_berangkat": tgl_ini, "tanggal_kembali": tgl_ini,
        "biaya_transport": 100000, "biaya_penginapan": 0, "uang_harian": 150000 }))).await;
    assert_eq!(s, StatusCode::OK, "{p3}");
    let pid3 = p3["id"].as_i64().unwrap();
    // Dewi punya atasan pada seed -> dua tingkat: persetujuan pertama
    // (Admin HR bertindak di tingkat atasan) baru MENUNGGU_HR dan
    // belum menyinkronkan absensi; persetujuan kedua final.
    assert_eq!(p3["status"], "MENUNGGU_ATASAN");
    let (s, v) = req(&app, Method::PUT, &format!("/api/perjalanan/{pid3}/status"), Some(&admin), Some(json!({ "status": "Disetujui" }))).await;
    assert_eq!(s, StatusCode::OK, "{v}");
    assert_eq!(v["status"], "MENUNGGU_HR");
    let (s, _) = req(&app, Method::PUT, &format!("/api/perjalanan/{pid3}/status"), Some(&admin), Some(json!({ "status": "Disetujui" }))).await;
    assert_eq!(s, StatusCode::OK);
    let (s, rows) = req(&app, Method::GET, &format!("/api/absensi?karyawan_id={dewi}&tanggal={tgl_ini}"), Some(&admin), None).await;
    assert_eq!(s, StatusCode::OK);
    let baris = rows.as_array().unwrap();
    assert_eq!(baris.len(), 1, "{rows}");
    assert_eq!(baris[0]["status"], status_awal, "baris lama tidak boleh ditimpa menjadi Dinas");

    // Ekspor CSV memuat pengajuan-pengajuan di atas.
    let (s, raw, ctype) = req_unduh(&app, "/api/perjalanan/ekspor", Some(&admin)).await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(ctype.as_deref(), Some("text/csv; charset=utf-8"));
    let csv = String::from_utf8(raw).unwrap();
    assert!(csv.starts_with("id,karyawan_id,karyawan_nama"), "{csv}");
    assert!(csv.contains("Surabaya") && csv.contains("Bandung") && csv.contains("2000000"), "{csv}");

    // DELETE perjalanan -> 405 format tunggal, barisnya tetap ada.
    let (s, v) = req(&app, Method::DELETE, &format!("/api/perjalanan/{pid}"), Some(&admin), None).await;
    assert_eq!(s, StatusCode::METHOD_NOT_ALLOWED, "{v}");
    assert_format_error(&v);
    let (s, v) = req(&app, Method::GET, &format!("/api/perjalanan/{pid}"), Some(&admin), None).await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(v["tujuan"], "Surabaya");
}

#[tokio::test]
async fn perjalanan_dinas_validasi_dan_dokumen() {
    let app = test_app("perjalananneg").await;
    let admin = token(&app, "admin@karsa.id", "admin123").await;
    let kary = token(&app, "karyawan@karsa.id", "karyawan123").await;

    let (s, list) = req(&app, Method::GET, "/api/karyawan?search=Dewi", Some(&admin), None).await;
    assert_eq!(s, StatusCode::OK);
    let kid = list[0]["id"].as_i64().unwrap();
    let dasar = json!({
        "karyawan_id": kid, "tujuan": "Medan", "keperluan": "Kunjungan proyek",
        "tanggal_berangkat": "2027-06-01", "tanggal_kembali": "2027-06-02",
        "biaya_transport": 100000, "biaya_penginapan": 200000, "uang_harian": 100000 });

    // Tanggal terbalik -> 400 format tunggal.
    let mut buruk = dasar.clone(); buruk["tanggal_kembali"] = json!("2027-05-31");
    let (s, v) = req(&app, Method::POST, "/api/perjalanan", Some(&admin), Some(buruk)).await;
    assert_eq!(s, StatusCode::BAD_REQUEST, "{v}");
    assert_format_error(&v);
    // Biaya negatif (setiap komponen) -> 400.
    for field in ["biaya_transport", "biaya_penginapan", "uang_harian"] {
        let mut buruk = dasar.clone(); buruk[field] = json!(-1);
        let (s, v) = req(&app, Method::POST, "/api/perjalanan", Some(&admin), Some(buruk)).await;
        assert_eq!(s, StatusCode::BAD_REQUEST, "{field}: {v}");
        assert_format_error(&v);
    }
    // Tujuan kosong -> 400; tanggal tidak valid -> 400.
    let mut buruk = dasar.clone(); buruk["tujuan"] = json!("  ");
    let (s, _) = req(&app, Method::POST, "/api/perjalanan", Some(&admin), Some(buruk)).await;
    assert_eq!(s, StatusCode::BAD_REQUEST);
    let mut buruk = dasar.clone(); buruk["tanggal_berangkat"] = json!("2027-13-01");
    let (s, _) = req(&app, Method::POST, "/api/perjalanan", Some(&admin), Some(buruk)).await;
    assert_eq!(s, StatusCode::BAD_REQUEST);
    // Karyawan tidak ada -> 404 format tunggal.
    let mut buruk = dasar.clone(); buruk["karyawan_id"] = json!(999999);
    let (s, v) = req(&app, Method::POST, "/api/perjalanan", Some(&admin), Some(buruk)).await;
    assert_eq!(s, StatusCode::NOT_FOUND, "{v}");
    assert_format_error(&v);
    // Id path non-numerik & 0 -> 400 format tunggal (bukan 404 bawaan).
    for uri in ["/api/perjalanan/abc", "/api/perjalanan/0"] {
        let (s, v) = req(&app, Method::GET, uri, Some(&admin), None).await;
        assert_eq!(s, StatusCode::BAD_REQUEST, "{uri}: {v}");
        assert_format_error(&v);
    }
    // Id sah tapi tidak ada -> 404; tanpa token -> 401.
    let (s, v) = req(&app, Method::GET, "/api/perjalanan/999999", Some(&admin), None).await;
    assert_eq!(s, StatusCode::NOT_FOUND, "{v}");
    assert_format_error(&v);
    let (s, v) = req(&app, Method::GET, "/api/perjalanan", None, None).await;
    assert_eq!(s, StatusCode::UNAUTHORIZED, "{v}");
    assert_format_error(&v);
    // Query tidak sah -> 400 format tunggal.
    for uri in ["/api/perjalanan?status=Ngawur", "/api/perjalanan?dari=2027-06-10&sampai=2027-06-01",
                "/api/perjalanan?dari=2027-13-01", "/api/perjalanan?karyawan_id=abc"] {
        let (s, v) = req(&app, Method::GET, uri, Some(&admin), None).await;
        assert_eq!(s, StatusCode::BAD_REQUEST, "{uri}: {v}");
        assert_format_error(&v);
    }
    // Status tidak sah pada PUT -> 400; status untuk id tak ada -> 404.
    let (s, p) = req(&app, Method::POST, "/api/perjalanan", Some(&admin), Some(dasar.clone())).await;
    assert_eq!(s, StatusCode::OK, "{p}");
    let pid = p["id"].as_i64().unwrap();
    let (s, v) = req(&app, Method::PUT, &format!("/api/perjalanan/{pid}/status"), Some(&admin), Some(json!({ "status": "Ngawur" }))).await;
    assert_eq!(s, StatusCode::BAD_REQUEST, "{v}");
    assert_format_error(&v);
    let (s, v) = req(&app, Method::PUT, "/api/perjalanan/999999/status", Some(&admin), Some(json!({ "status": "Disetujui" }))).await;
    assert_eq!(s, StatusCode::NOT_FOUND, "{v}");

    // --- Dokumen DINAS ---
    // Unggah Surat Tugas (PDF) oleh peran Karyawan (akun tertaut ke
    // Dewi, pemilik pengajuan ini) -> 200, pemilik_tipe DINAS.
    let pdf: &[u8] = b"%PDF-1.4\n% surat tugas uji perjalanan\n%%EOF";
    let (s, v) = unggah_dok(&app, &format!("/api/perjalanan/{pid}/dokumen"), Some(&kary), "Surat Tugas", "tugas.pdf", pdf).await;
    assert_eq!(s, StatusCode::OK, "{v}");
    assert_eq!(v["pemilik_tipe"], "DINAS");
    assert_eq!(v["kategori"], "Surat Tugas");
    let did = v["id"].as_i64().unwrap();
    // Daftar memuatnya (admin & akun tertaut sama-sama boleh).
    let (s, rows) = req(&app, Method::GET, &format!("/api/perjalanan/{pid}/dokumen"), Some(&kary), None).await;
    assert_eq!(s, StatusCode::OK, "{rows}");
    assert_eq!(rows.as_array().unwrap().len(), 1);
    // Unduh -> byte identik.
    let (s, raw, _) = req_unduh(&app, &format!("/api/dokumen/{did}/unduh"), Some(&admin)).await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(raw, pdf);
    // Kategori milik pemilik lain -> 400; DOCX untuk DINAS -> 415;
    // pemilik perjalanan tidak ada -> 404.
    let (s, v) = unggah_dok(&app, &format!("/api/perjalanan/{pid}/dokumen"), Some(&admin), "KTP", "ktp.pdf", pdf).await;
    assert_eq!(s, StatusCode::BAD_REQUEST, "{v}");
    assert_format_error(&v);
    let mut docx: Vec<u8> = b"PK\x03\x04".to_vec();
    docx.extend_from_slice(b"isi-docx-dinas");
    let (s, _) = unggah_dok(&app, &format!("/api/perjalanan/{pid}/dokumen"), Some(&admin), "Bukti Transport", "tiket.docx", &docx).await;
    assert_eq!(s, StatusCode::UNSUPPORTED_MEDIA_TYPE);
    let (s, v) = unggah_dok(&app, "/api/perjalanan/999999/dokumen", Some(&admin), "Surat Tugas", "tugas.pdf", pdf).await;
    assert_eq!(s, StatusCode::NOT_FOUND, "{v}");

    // TANPA aturan blokir persetujuan: pengajuan tanpa lampiran pun
    // boleh disetujui (beda dengan cuti sakit > 1 hari). Dewi punya
    // atasan -> perlu dua persetujuan (tingkat atasan lalu HR).
    let mut lain = dasar.clone(); lain["tujuan"] = json!("Semarang");
    let (s, p2) = req(&app, Method::POST, "/api/perjalanan", Some(&admin), Some(lain)).await;
    assert_eq!(s, StatusCode::OK, "{p2}");
    let pid2 = p2["id"].as_i64().unwrap();
    let (s, v) = req(&app, Method::PUT, &format!("/api/perjalanan/{pid2}/status"), Some(&admin), Some(json!({ "status": "Disetujui" }))).await;
    assert_eq!(s, StatusCode::OK, "{v}");
    assert_eq!(v["status"], "MENUNGGU_HR");
    let (s, v) = req(&app, Method::PUT, &format!("/api/perjalanan/{pid2}/status"), Some(&admin), Some(json!({ "status": "Disetujui" }))).await;
    assert_eq!(s, StatusCode::OK, "{v}");
    assert_eq!(v["status"], "Disetujui");
}

// =============================================================
// Test modul pengembangan (migrasi 007-012): parameter, payroll
// resmi, lembur, kalender & saldo cuti, kontrak, persetujuan
// berjenjang.
// =============================================================

async fn buat_karyawan(app: &Router, admin: &str, nama: &str, email: &str, gaji: i64, ekstra: Value) -> Value {
    let mut body = json!({
        "nama": nama, "email": email, "telepon": "0812",
        "divisi": "Operasional", "jabatan": "Staff", "status": "Aktif",
        "tanggal_masuk": "2024-01-02", "gaji_pokok": gaji });
    if let (Some(obj), Some(ext)) = (body.as_object_mut(), ekstra.as_object()) {
        for (k, v) in ext { obj.insert(k.clone(), v.clone()); }
    }
    let (s, v) = req(app, Method::POST, "/api/karyawan", Some(admin), Some(body)).await;
    assert_eq!(s, StatusCode::OK, "{v}");
    v
}

#[tokio::test]
async fn parameter_versi_peran_dan_rentang() {
    let app = test_app("parameter").await;
    let admin = token(&app, "admin@karsa.id", "admin123").await;
    let manajer = token(&app, "manajer@karsa.id", "manajer123").await;
    let kary = token(&app, "karyawan@karsa.id", "karyawan123").await;

    // Semua login boleh membaca; nilai bawaan regulasi ter-seed.
    let (s, rows) = req(&app, Method::GET, "/api/parameter", Some(&kary), None).await;
    assert_eq!(s, StatusCode::OK, "{rows}");
    let kes = rows.as_array().unwrap().iter().find(|r| r["kunci"] == "bpjs_kes.persen_karyawan").expect("parameter kes ada");
    assert_eq!(kes["nilai"], "1");
    assert_eq!(kes["jenis"], "REGULASI");
    assert_eq!(kes["menyimpang_regulasi"], false);
    let jp = rows.as_array().unwrap().iter().find(|r| r["kunci"] == "bpjs_tk.jp.plafon_dasar").expect("parameter jp ada");
    assert_eq!(jp["nilai"], "11086300", "plafon JP memakai angka terkonfirmasi 2026");

    // Ubah parameter: hanya Admin HR.
    for t in [&kary, &manajer] {
        let (s, v) = req(&app, Method::PUT, "/api/parameter/bpjs_kes.persen_karyawan", Some(t), Some(json!({
            "nilai": "2", "alasan": "uji peran" }))).await;
        assert_eq!(s, StatusCode::FORBIDDEN, "{v}");
        assert_format_error(&v);
    }
    // Nilai di luar rentang sah -> 400; tanpa alasan -> 400.
    let (s, v) = req(&app, Method::PUT, "/api/parameter/bpjs_kes.persen_karyawan", Some(&admin), Some(json!({
        "nilai": "150", "alasan": "uji rentang" }))).await;
    assert_eq!(s, StatusCode::BAD_REQUEST, "{v}");
    assert_format_error(&v);
    let (s, _) = req(&app, Method::PUT, "/api/parameter/bpjs_kes.persen_karyawan", Some(&admin), Some(json!({
        "nilai": "2" }))).await;
    assert_eq!(s, StatusCode::BAD_REQUEST);
    // Kunci tidak dikenal -> 404.
    let (s, _) = req(&app, Method::PUT, "/api/parameter/kunci.ngawur", Some(&admin), Some(json!({
        "nilai": "2", "alasan": "uji" }))).await;
    assert_eq!(s, StatusCode::NOT_FOUND);

    // Admin mengubah -> versi BARU (riwayat 2 baris), nilai aktif
    // berubah dan ditandai menyimpang dari regulasi (1%).
    let (s, v) = req(&app, Method::PUT, "/api/parameter/bpjs_kes.persen_karyawan", Some(&admin), Some(json!({
        "nilai": "2", "berlaku_mulai": "2026-01-01", "alasan": "Kebijakan perusahaan uji" }))).await;
    assert_eq!(s, StatusCode::OK, "{v}");
    assert_eq!(v["nilai"], "2");
    assert_eq!(v["menyimpang_regulasi"], true);
    let (s, riwayat) = req(&app, Method::GET, "/api/parameter/riwayat?kunci=bpjs_kes.persen_karyawan", Some(&admin), None).await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(riwayat.as_array().unwrap().len(), 2, "{riwayat}");

    // Tabel referensi pajak ter-seed sebagai data.
    let (s, r) = req(&app, Method::GET, "/api/parameter/referensi", Some(&admin), None).await;
    assert_eq!(s, StatusCode::OK, "{r}");
    assert_eq!(r["ptkp"].as_array().unwrap().len(), 8);
    assert!(r["ter"].as_array().unwrap().len() >= 120, "tabel TER A/B/C lengkap");
    let ter_a_15 = r["ter"].as_array().unwrap().iter()
        .find(|t| t["kategori"] == "A" && t["batas_bawah"] == 7500000 && t["batas_atas"] == 8550000)
        .expect("lapisan TER A 1,5% ada");
    assert_eq!(ter_a_15["tarif_persen"], 1.5);
}

#[tokio::test]
async fn payroll_kriteria_angka_dokumen() {
    let app = test_app("kriteria").await;
    let admin = token(&app, "admin@karsa.id", "admin123").await;

    // CONTOH 1 dokumen: Nur Hidayah (seed) TK/0 pokok Rp8.000.000
    // tanpa komponen -> PPh 121.008, bersih 7.558.992.
    let (s, rows) = req(&app, Method::POST, "/api/payroll/generate", Some(&admin), Some(json!({ "periode": "2099-03" }))).await;
    assert_eq!(s, StatusCode::OK, "{rows}");
    let nur = rows.as_array().unwrap().iter().find(|r| r["karyawan_nama"] == "Nur Hidayah").expect("payroll Nur ada");
    assert_eq!(nur["pph21"], 121_008, "{nur}");
    assert_eq!(nur["gaji_bersih"], 7_558_992, "{nur}");
    assert_eq!(nur["bruto_pajak"], 8_067_200);
    assert_eq!(nur["total_beban_perusahaan"], 8_843_200); // 8jt + iuran perusahaan 843.200

    // CONTOH 2 dokumen (plafon JP baru): karyawan baru K/1 pokok
    // Rp15.000.000 + komponen "Tunjangan Jabatan" 10% PERSEN_POKOK.
    let k2 = buat_karyawan(&app, &admin, "Kriteria Dua", "kriteria.dua@karsa.id", 15_000_000,
        json!({ "status_ptkp": "K/1" })).await;
    let kid2 = k2["id"].as_i64().unwrap();
    let (s, komps) = req(&app, Method::GET, "/api/komponen-gaji", Some(&admin), None).await;
    assert_eq!(s, StatusCode::OK, "{komps}");
    let tj = komps.as_array().unwrap().iter().find(|k| k["nama"] == "Tunjangan Jabatan").expect("komponen seed ada");
    let tjid = tj["id"].as_i64().unwrap();
    let (s, v) = req(&app, Method::POST, &format!("/api/karyawan/{kid2}/komponen"), Some(&admin), Some(json!({ "komponen_id": tjid }))).await;
    assert_eq!(s, StatusCode::OK, "{v}");

    let (s, rows) = req(&app, Method::POST, "/api/payroll/generate", Some(&admin), Some(json!({ "periode": "2099-04" }))).await;
    assert_eq!(s, StatusCode::OK, "{rows}");
    let row = rows.as_array().unwrap().iter().find(|r| r["karyawan_id"].as_i64() == Some(kid2)).expect("payroll kriteria 2 ada");
    assert_eq!(row["tunjangan"], 1_500_000);
    assert_eq!(row["pph21"], 1_164_702, "{row}");
    assert_eq!(row["gaji_bersih"], 14_774_435, "{row}");

    // DESEMBER: karyawan 8jt TK/0 digaji Jan-Nov 2027 (TER), lalu
    // Desember direkonsiliasi tahunan -> PPh 423.212 persis dokumen.
    let kd = buat_karyawan(&app, &admin, "Desember Orang", "desember.orang@karsa.id", 8_000_000, json!({})).await;
    let kdes = kd["id"].as_i64().unwrap();
    for bulan in 1..=11 {
        let (s, _) = req(&app, Method::POST, "/api/payroll/generate", Some(&admin), Some(json!({ "periode": format!("2027-{bulan:02}") }))).await;
        assert_eq!(s, StatusCode::OK);
    }
    let (s, rows) = req(&app, Method::POST, "/api/payroll/generate", Some(&admin), Some(json!({ "periode": "2027-12" }))).await;
    assert_eq!(s, StatusCode::OK, "{rows}");
    let des = rows.as_array().unwrap().iter().find(|r| r["karyawan_id"].as_i64() == Some(kdes)).expect("payroll Desember ada");
    assert_eq!(des["bulan_terakhir"], true);
    assert_eq!(des["pph21"], 423_212, "{des}");
}

#[tokio::test]
async fn lembur_hitung_dan_masuk_payroll() {
    let app = test_app("lembur").await;
    let admin = token(&app, "admin@karsa.id", "admin123").await;
    // Pokok 8.650.000 tanpa tunjangan tetap -> upah sejam tepat 50.000.
    let k = buat_karyawan(&app, &admin, "Lembur Orang", "lembur.orang@karsa.id", 8_650_000, json!({})).await;
    let kid = k["id"].as_i64().unwrap();

    // Hari kerja Senin 2026-12-07, 17:00-20:00 (3 jam) -> 275.000.
    let (s, l) = req(&app, Method::POST, "/api/lembur", Some(&admin), Some(json!({
        "karyawan_id": kid, "tanggal": "2026-12-07", "jam_mulai": "17:00", "jam_selesai": "20:00",
        "jenis": "HARI_KERJA", "alasan": "Tutup buku" }))).await;
    assert_eq!(s, StatusCode::OK, "{l}");
    assert_eq!(l["status"], "MENUNGGU_HR");
    assert_eq!(l["upah_sejam"], 50_000);
    assert_eq!(l["total_upah"], 275_000);
    let lid = l["id"].as_i64().unwrap();

    // Hari libur Minggu 2026-12-13, 08:00-17:00 (9 jam), pola 5 hari
    // (bawaan tanpa jam kerja) -> 8x2 + 1x3 = 19 x 50.000 = 950.000.
    let (s, l2) = req(&app, Method::POST, "/api/lembur", Some(&admin), Some(json!({
        "karyawan_id": kid, "tanggal": "2026-12-13", "jam_mulai": "08:00", "jam_selesai": "17:00",
        "jenis": "HARI_LIBUR", "alasan": "Maintenance" }))).await;
    assert_eq!(s, StatusCode::OK, "{l2}");
    assert_eq!(l2["total_upah"], 950_000, "{l2}");
    let lid2 = l2["id"].as_i64().unwrap();

    // Setujui keduanya (tanpa atasan: satu tingkat HR).
    for id in [lid, lid2] {
        let (s, v) = req(&app, Method::PUT, &format!("/api/lembur/{id}/status"), Some(&admin), Some(json!({ "status": "Disetujui" }))).await;
        assert_eq!(s, StatusCode::OK, "{v}");
        assert_eq!(v["status"], "Disetujui");
    }

    // Generate payroll Desember 2026: upah lembur masuk sebagai
    // penghasilan (kolom tunjangan agregat memuatnya).
    let (s, rows) = req(&app, Method::POST, "/api/payroll/generate", Some(&admin), Some(json!({ "periode": "2026-12" }))).await;
    assert_eq!(s, StatusCode::OK, "{rows}");
    let row = rows.as_array().unwrap().iter().find(|r| r["karyawan_id"].as_i64() == Some(kid)).expect("payroll lembur ada");
    assert_eq!(row["tunjangan"], 1_225_000, "{row}");
    assert!(row["detail"].as_array().unwrap().iter().any(|d| d["nama"] == "Upah Lembur"), "{row}");

    // Baris lembur tertandai masuk payroll.
    let (s, l) = req(&app, Method::GET, &format!("/api/lembur/{lid}"), Some(&admin), None).await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(l["masuk_payroll"], true);

    // DELETE lembur -> 405.
    let (s, v) = req(&app, Method::DELETE, &format!("/api/lembur/{lid}"), Some(&admin), None).await;
    assert_eq!(s, StatusCode::METHOD_NOT_ALLOWED, "{v}");
    assert_format_error(&v);
}

#[tokio::test]
async fn saldo_cuti_kurang_ditolak_dan_kalender() {
    let app = test_app("saldo").await;
    let admin = token(&app, "admin@karsa.id", "admin123").await;
    let k = buat_karyawan(&app, &admin, "Saldo Orang", "saldo.orang@karsa.id", 6_000_000, json!({})).await;
    let kid = k["id"].as_i64().unwrap();

    // Master jenis cuti dari data (bukan enum).
    let (s, jenis) = req(&app, Method::GET, "/api/jenis-cuti", Some(&admin), None).await;
    assert_eq!(s, StatusCode::OK, "{jenis}");
    let tahunan = jenis.as_array().unwrap().iter().find(|j| j["kode"] == "TAHUNAN").expect("master tahunan ada");
    assert_eq!(tahunan["kuota_hari"], 12.0);
    let jid = tahunan["id"].as_i64().unwrap();

    // 13 hari kerja (4-20 Jan 2027) melebihi kuota 12 -> 400.
    let (s, v) = req(&app, Method::POST, "/api/cuti", Some(&admin), Some(json!({
        "karyawan_id": kid, "jenis": "Cuti Tahunan", "jenis_cuti_id": jid,
        "tanggal_mulai": "2027-01-04", "tanggal_selesai": "2027-01-20", "alasan": "Terlalu lama" }))).await;
    assert_eq!(s, StatusCode::BAD_REQUEST, "{v}");
    assert_format_error(&v);

    // 12 hari kerja (4-19 Jan 2027) pas kuota -> diterima.
    let (s, c) = req(&app, Method::POST, "/api/cuti", Some(&admin), Some(json!({
        "karyawan_id": kid, "jenis": "Cuti Tahunan", "jenis_cuti_id": jid,
        "tanggal_mulai": "2027-01-04", "tanggal_selesai": "2027-01-19", "alasan": "Pas kuota" }))).await;
    assert_eq!(s, StatusCode::OK, "{c}");
    assert_eq!(c["jumlah_hari"], 12.0);
    assert_eq!(c["jenis"], "Cuti Tahunan");

    // Kalender: libur 2026 ter-seed; tambah libur khusus oleh Admin.
    let (s, libur) = req(&app, Method::GET, "/api/kalender/libur?tahun=2026", Some(&admin), None).await;
    assert_eq!(s, StatusCode::OK, "{libur}");
    assert!(libur.as_array().unwrap().len() >= 20, "libur nasional + cuti bersama 2026");
    assert!(libur.as_array().unwrap().iter().any(|h| h["tanggal"] == "2026-12-25"));
    let (s, v) = req(&app, Method::POST, "/api/kalender/libur", Some(&admin), Some(json!({
        "tanggal": "2027-02-01", "nama": "Libur Khusus Uji", "jenis": "KHUSUS" }))).await;
    assert_eq!(s, StatusCode::OK, "{v}");
    // Tanggal ganda -> 409.
    let (s, v) = req(&app, Method::POST, "/api/kalender/libur", Some(&admin), Some(json!({
        "tanggal": "2027-02-01", "nama": "Duplikat", "jenis": "KHUSUS" }))).await;
    assert_eq!(s, StatusCode::CONFLICT, "{v}");
}

#[tokio::test]
async fn kontrak_kompensasi_perpanjang_dan_pengingat() {
    let app = test_app("kontrak").await;
    let admin = token(&app, "admin@karsa.id", "admin123").await;
    let k = buat_karyawan(&app, &admin, "Kontrak Orang", "kontrak.orang@karsa.id", 6_000_000, json!({})).await;
    let kid = k["id"].as_i64().unwrap();

    // PKWT 12 bulan upah 6jt -> estimasi kompensasi 6.000.000.
    let (s, c) = req(&app, Method::POST, "/api/kontrak", Some(&admin), Some(json!({
        "karyawan_id": kid, "jenis": "PKWT", "nomor_kontrak": "PKWT/UJI/001",
        "tanggal_mulai": "2025-06-01", "tanggal_selesai": "2026-05-31" }))).await;
    assert_eq!(s, StatusCode::OK, "{c}");
    assert_eq!(c["estimasi_kompensasi"], 6_000_000, "{c}");
    let cid = c["id"].as_i64().unwrap();

    // Selesaikan -> kompensasi terhitung tersimpan.
    let (s, v) = req(&app, Method::PUT, &format!("/api/kontrak/{cid}/status"), Some(&admin), Some(json!({ "status": "Berakhir" }))).await;
    assert_eq!(s, StatusCode::OK, "{v}");
    assert_eq!(v["status"], "Berakhir");
    assert_eq!(v["kompensasi"], 6_000_000);

    // PKWTT dengan masa percobaan > 3 bulan -> 400.
    let (s, v) = req(&app, Method::POST, "/api/kontrak", Some(&admin), Some(json!({
        "karyawan_id": kid, "jenis": "PKWTT", "nomor_kontrak": "PKWTT/UJI/001",
        "tanggal_mulai": "2026-06-01", "masa_percobaan_bulan": 6 }))).await;
    assert_eq!(s, StatusCode::BAD_REQUEST, "{v}");
    // PKWT tanpa tanggal selesai -> 400.
    let (s, _) = req(&app, Method::POST, "/api/kontrak", Some(&admin), Some(json!({
        "karyawan_id": kid, "jenis": "PKWT", "nomor_kontrak": "PKWT/UJI/002",
        "tanggal_mulai": "2026-06-01" }))).await;
    assert_eq!(s, StatusCode::BAD_REQUEST);

    // Perpanjang: baris baru tertaut, baris lama DIPERPANJANG.
    let (s, c2) = req(&app, Method::POST, "/api/kontrak", Some(&admin), Some(json!({
        "karyawan_id": kid, "jenis": "PKWT", "nomor_kontrak": "PKWT/UJI/003",
        "tanggal_mulai": "2026-06-01", "tanggal_selesai": "2026-11-30" }))).await;
    assert_eq!(s, StatusCode::OK, "{c2}");
    let cid2 = c2["id"].as_i64().unwrap();
    let (s, baru) = req(&app, Method::POST, &format!("/api/kontrak/{cid2}/perpanjang"), Some(&admin), Some(json!({
        "tanggal_selesai_baru": "2027-11-30" }))).await;
    assert_eq!(s, StatusCode::OK, "{baru}");
    assert_eq!(baru["kontrak_sebelumnya_id"], cid2);
    let (s, lama) = req(&app, Method::GET, &format!("/api/kontrak/{cid2}"), Some(&admin), None).await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(lama["status"], "Diperpanjang");

    // Pengingat: kontrak berakhir <= 30 hari dari hari ini tampil di
    // endpoint segera-berakhir dan widget dashboard.
    let today = chrono::Local::now().date_naive();
    let selesai = (today + chrono::Duration::days(10)).format("%Y-%m-%d").to_string();
    let mulai = (today - chrono::Duration::days(80)).format("%Y-%m-%d").to_string();
    let (s, c3) = req(&app, Method::POST, "/api/kontrak", Some(&admin), Some(json!({
        "karyawan_id": kid, "jenis": "PKWT", "nomor_kontrak": "PKWT/UJI/004",
        "tanggal_mulai": mulai, "tanggal_selesai": selesai }))).await;
    assert_eq!(s, StatusCode::OK, "{c3}");
    let (s, rows) = req(&app, Method::GET, "/api/kontrak/segera-berakhir", Some(&admin), None).await;
    assert_eq!(s, StatusCode::OK, "{rows}");
    assert!(rows.as_array().unwrap().iter().any(|r| r["nomor_kontrak"] == "PKWT/UJI/004"), "{rows}");
    let (s, d) = req(&app, Method::GET, "/api/dashboard", Some(&admin), None).await;
    assert_eq!(s, StatusCode::OK);
    assert!(d["kontrak_segera_berakhir"].as_array().unwrap().iter().any(|r| r["nomor_kontrak"] == "PKWT/UJI/004"), "{d}");
}

#[tokio::test]
async fn berjenjang_lembur_dua_tingkat_dan_penolakan_final() {
    let app = test_app("berjenjang").await;
    let admin = token(&app, "admin@karsa.id", "admin123").await;
    let a = buat_karyawan(&app, &admin, "Atasan Orang", "atasan.orang@karsa.id", 9_000_000, json!({})).await;
    let aid = a["id"].as_i64().unwrap();
    // Bawahan dengan atasan A; atasan diri sendiri -> 400; atasan
    // tidak ada -> 404.
    let b = buat_karyawan(&app, &admin, "Bawahan Orang", "bawahan.orang@karsa.id", 7_000_000, json!({ "atasan_id": aid })).await;
    let bid = b["id"].as_i64().unwrap();
    assert_eq!(b["atasan_id"], aid);
    let (s, v) = req(&app, Method::PUT, &format!("/api/karyawan/{bid}"), Some(&admin), Some(json!({
        "nama": "Bawahan Orang", "email": "bawahan.orang@karsa.id", "telepon": "0812",
        "divisi": "Operasional", "jabatan": "Staff", "status": "Aktif",
        "tanggal_masuk": "2024-01-02", "gaji_pokok": 7000000, "atasan_id": bid }))).await;
    assert_eq!(s, StatusCode::BAD_REQUEST, "{v}");
    let (s, v) = req(&app, Method::PUT, &format!("/api/karyawan/{bid}"), Some(&admin), Some(json!({
        "nama": "Bawahan Orang", "email": "bawahan.orang@karsa.id", "telepon": "0812",
        "divisi": "Operasional", "jabatan": "Staff", "status": "Aktif",
        "tanggal_masuk": "2024-01-02", "gaji_pokok": 7000000, "atasan_id": 999999 }))).await;
    assert_eq!(s, StatusCode::NOT_FOUND, "{v}");

    // Lembur bawahan mulai di MENUNGGU_ATASAN; Admin menyetujui
    // tingkat 1 -> MENUNGGU_HR; tingkat 2 -> Disetujui.
    let (s, l) = req(&app, Method::POST, "/api/lembur", Some(&admin), Some(json!({
        "karyawan_id": bid, "tanggal": "2026-12-07", "jam_mulai": "17:00", "jam_selesai": "19:00",
        "jenis": "HARI_KERJA", "alasan": "Proyek" }))).await;
    assert_eq!(s, StatusCode::OK, "{l}");
    assert_eq!(l["status"], "MENUNGGU_ATASAN");
    assert_eq!(l["status_label"], "Menunggu Atasan");
    let lid = l["id"].as_i64().unwrap();
    let (s, v) = req(&app, Method::PUT, &format!("/api/lembur/{lid}/status"), Some(&admin), Some(json!({ "status": "Disetujui" }))).await;
    assert_eq!(s, StatusCode::OK, "{v}");
    assert_eq!(v["status"], "MENUNGGU_HR");
    let (s, v) = req(&app, Method::PUT, &format!("/api/lembur/{lid}/status"), Some(&admin), Some(json!({ "status": "Disetujui" }))).await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(v["status"], "Disetujui");

    // Penolakan di tingkat 1 langsung final; aksi lanjutan -> 400.
    let (s, l2) = req(&app, Method::POST, "/api/lembur", Some(&admin), Some(json!({
        "karyawan_id": bid, "tanggal": "2026-12-08", "jam_mulai": "17:00", "jam_selesai": "19:00",
        "jenis": "HARI_KERJA", "alasan": "Proyek" }))).await;
    assert_eq!(s, StatusCode::OK, "{l2}");
    let lid2 = l2["id"].as_i64().unwrap();
    let (s, v) = req(&app, Method::PUT, &format!("/api/lembur/{lid2}/status"), Some(&admin), Some(json!({ "status": "Ditolak" }))).await;
    assert_eq!(s, StatusCode::OK, "{v}");
    assert_eq!(v["status"], "Ditolak");
    let (s, _) = req(&app, Method::PUT, &format!("/api/lembur/{lid2}/status"), Some(&admin), Some(json!({ "status": "Disetujui" }))).await;
    assert_eq!(s, StatusCode::BAD_REQUEST);
}

// =====================================================================
// RONDE PELENGKAPAN 2026-12-09 (migrasi 013-017): komponen edit,
// gender cuti, UMP/UMK, karier/SP, klaim & kasbon, audit, impor,
// rekap pajak, self-service, lokasi check-in.
// =====================================================================

/// Unggah CSV impor (multipart, hanya field "file").
async fn unggah_csv(app: &Router, token: &str, csv: &str) -> (StatusCode, Value) {
    let boundary = "----karsatestboundary1234";
    let mut body: Vec<u8> = Vec::new();
    body.extend_from_slice(format!("--{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"impor.csv\"\r\nContent-Type: text/csv\r\n\r\n").as_bytes());
    body.extend_from_slice(csv.as_bytes());
    body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());
    let req = Request::builder().method(Method::POST).uri("/api/karyawan/impor")
        .header(header::AUTHORIZATION, format!("Bearer {token}"))
        .header(header::CONTENT_TYPE, format!("multipart/form-data; boundary={boundary}"))
        .body(Body::from(body)).unwrap();
    let resp = app.clone().oneshot(req).await.unwrap();
    let status = resp.status();
    let raw = axum::body::to_bytes(resp.into_body(), usize::MAX).await.unwrap();
    (status, serde_json::from_slice(&raw).unwrap_or(Value::Null))
}

async fn cari_karyawan(app: &Router, admin: &str, email: &str) -> Value {
    // Parameter `search` API mencocokkan NAMA (LIKE), jadi ambil
    // semua lalu saring email di sisi test.
    let (s, v) = req(app, Method::GET, "/api/karyawan", Some(admin), None).await;
    assert_eq!(s, StatusCode::OK);
    v.as_array().unwrap().iter().find(|k| k["email"] == email).cloned().expect("karyawan seed harus ada")
}

#[tokio::test]
async fn komponen_edit_mengubah_generate_berikutnya() {
    let app = test_app("komponen_edit").await;
    let admin = token(&app, "admin@karsa.id", "admin123").await;
    // Komponen NOMINAL baru.
    let (s, komp) = req(&app, Method::POST, "/api/komponen-gaji", Some(&admin), Some(json!({
        "nama": "Tunjangan Uji Edit", "jenis": "PENGHASILAN", "basis": "NOMINAL",
        "nilai_nominal": 500000, "kena_pajak": true, "masuk_dasar_bpjs": false, "tetap": false
    }))).await;
    assert_eq!(s, StatusCode::OK, "{komp}");
    let komp_id = komp["id"].as_i64().unwrap();
    // Karyawan baru + penugasan komponen.
    let k = buat_karyawan(&app, &admin, "Uji Komponen", "uji.komponen@karsa.id", 8_000_000, json!({})).await;
    let kid = k["id"].as_i64().unwrap();
    let (s, _) = req(&app, Method::POST, &format!("/api/karyawan/{kid}/komponen"), Some(&admin),
        Some(json!({ "komponen_id": komp_id }))).await;
    assert_eq!(s, StatusCode::OK);
    // Generate periode 1: tunjangan memuat 500rb.
    let (s, _) = req(&app, Method::POST, "/api/payroll/generate", Some(&admin), Some(json!({ "periode": "2027-01" }))).await;
    assert_eq!(s, StatusCode::OK);
    let (s, slips) = req(&app, Method::GET, "/api/payroll?periode=2027-01", Some(&admin), None).await;
    assert_eq!(s, StatusCode::OK);
    let slip1 = slips.as_array().unwrap().iter().find(|p| p["karyawan_id"].as_i64() == Some(kid)).unwrap();
    assert!(slip1["detail"].as_array().unwrap().iter().any(|d| d["nama"] == "Tunjangan Uji Edit" && d["jumlah"].as_i64() == Some(500_000)), "{slip1}");
    // Edit definisi LENGKAP lewat PUT (nilai + aktif sekalian).
    let (s, diubah) = req(&app, Method::PUT, &format!("/api/komponen-gaji/{komp_id}"), Some(&admin), Some(json!({
        "nama": "Tunjangan Uji Edit", "jenis": "PENGHASILAN", "basis": "NOMINAL",
        "nilai_nominal": 900000, "kena_pajak": true, "masuk_dasar_bpjs": false, "tetap": true, "aktif": true
    }))).await;
    assert_eq!(s, StatusCode::OK, "{diubah}");
    assert_eq!(diubah["nilai_nominal"], 900_000);
    // Validasi edit sama seperti buat: NOMINAL tanpa nominal -> 400.
    let (s, e) = req(&app, Method::PUT, &format!("/api/komponen-gaji/{komp_id}"), Some(&admin), Some(json!({
        "nama": "Tunjangan Uji Edit", "jenis": "PENGHASILAN", "basis": "NOMINAL", "kena_pajak": true
    }))).await;
    assert_eq!(s, StatusCode::BAD_REQUEST);
    assert_format_error(&e);
    // Generate periode 2 memakai definisi BARU (900rb).
    let (s, _) = req(&app, Method::POST, "/api/payroll/generate", Some(&admin), Some(json!({ "periode": "2027-02" }))).await;
    assert_eq!(s, StatusCode::OK);
    let (s, slips) = req(&app, Method::GET, "/api/payroll?periode=2027-02", Some(&admin), None).await;
    assert_eq!(s, StatusCode::OK);
    let slip2 = slips.as_array().unwrap().iter().find(|p| p["karyawan_id"].as_i64() == Some(kid)).unwrap();
    assert!(slip2["detail"].as_array().unwrap().iter().any(|d| d["nama"] == "Tunjangan Uji Edit" && d["jumlah"].as_i64() == Some(900_000)), "{slip2}");
}

#[tokio::test]
async fn cuti_khusus_gender_ditegakkan() {
    let app = test_app("gender_cuti").await;
    let admin = token(&app, "admin@karsa.id", "admin123").await;
    let (s, jenis) = req(&app, Method::GET, "/api/jenis-cuti", Some(&admin), None).await;
    assert_eq!(s, StatusCode::OK);
    let melahirkan = jenis.as_array().unwrap().iter().find(|j| j["kode"] == "MELAHIRKAN").expect("master Melahirkan ada").clone();
    let jid = melahirkan["id"].as_i64().unwrap();
    // Karyawan L mengajukan Cuti Melahirkan -> 400 VALIDATION_ERROR.
    let laki = buat_karyawan(&app, &admin, "Uji Laki", "uji.laki@karsa.id", 7_000_000, json!({ "jenis_kelamin": "L" })).await;
    let (s, e) = req(&app, Method::POST, "/api/cuti", Some(&admin), Some(json!({
        "karyawan_id": laki["id"], "jenis": "Cuti Melahirkan", "jenis_cuti_id": jid,
        "tanggal_mulai": "2027-03-01", "tanggal_selesai": "2027-03-30", "alasan": "uji"
    }))).await;
    assert_eq!(s, StatusCode::BAD_REQUEST, "{e}");
    assert_format_error(&e);
    // Karyawan P dengan jenis yang sama -> diterima.
    let perempuan = buat_karyawan(&app, &admin, "Uji Perempuan", "uji.perempuan@karsa.id", 7_000_000, json!({ "jenis_kelamin": "P" })).await;
    let (s, v) = req(&app, Method::POST, "/api/cuti", Some(&admin), Some(json!({
        "karyawan_id": perempuan["id"], "jenis": "Cuti Melahirkan", "jenis_cuti_id": jid,
        "tanggal_mulai": "2027-03-01", "tanggal_selesai": "2027-03-30", "alasan": "uji"
    }))).await;
    assert_eq!(s, StatusCode::OK, "{v}");
    // Jenis kelamin tidak sah pada form karyawan -> 400.
    let (s, e) = req(&app, Method::POST, "/api/karyawan", Some(&admin), Some(json!({
        "nama": "Uji X", "email": "uji.x@karsa.id", "divisi": "Operasional", "jabatan": "Staf",
        "tanggal_masuk": "2024-01-02", "gaji_pokok": 5000000, "jenis_kelamin": "X"
    }))).await;
    assert_eq!(s, StatusCode::BAD_REQUEST);
    assert_format_error(&e);
}

#[tokio::test]
async fn ump_master_dan_peringatan() {
    let app = test_app("ump").await;
    let admin = token(&app, "admin@karsa.id", "admin123").await;
    let manajer = token(&app, "manajer@karsa.id", "manajer123").await;
    // Seed UMP 2026 terverifikasi tersedia.
    let (s, rows) = req(&app, Method::GET, "/api/upah-minimum?tahun=2026", Some(&admin), None).await;
    assert_eq!(s, StatusCode::OK);
    let jambi = rows.as_array().unwrap().iter().find(|r| r["provinsi"] == "Jambi" && r["kabupaten_kota"].is_null()).expect("UMP Jambi ada").clone();
    assert_eq!(jambi["nilai"], 3_471_497);
    // Peringatan: Eko Purnomo (DKI Jakarta, Rp5,2jt < UMP DKI) tampil.
    let (s, peringatan) = req(&app, Method::GET, "/api/upah-minimum/peringatan", Some(&admin), None).await;
    assert_eq!(s, StatusCode::OK);
    assert!(peringatan.as_array().unwrap().iter().any(|p| p["karyawan_nama"] == "Eko Purnomo" && p["upah_minimum"].as_i64() == Some(5_729_876)), "{peringatan}");
    // CRUD: Manajer ditolak 403; Admin dapat; duplikat 409.
    let (s, _) = req(&app, Method::POST, "/api/upah-minimum", Some(&manajer), Some(json!({
        "provinsi": "Papua Uji", "tahun": 2026, "nilai": 4000000
    }))).await;
    assert_eq!(s, StatusCode::FORBIDDEN);
    let (s, _) = req(&app, Method::POST, "/api/upah-minimum", Some(&admin), Some(json!({
        "provinsi": "Papua Uji", "tahun": 2026, "nilai": 4000000
    }))).await;
    assert_eq!(s, StatusCode::OK);
    let (s, e) = req(&app, Method::POST, "/api/upah-minimum", Some(&admin), Some(json!({
        "provinsi": "Papua Uji", "tahun": 2026, "nilai": 4100000
    }))).await;
    assert_eq!(s, StatusCode::CONFLICT);
    assert_format_error(&e);
}

#[tokio::test]
async fn karier_dan_sp_aktif() {
    let app = test_app("karier_sp").await;
    let admin = token(&app, "admin@karsa.id", "admin123").await;
    let manajer = token(&app, "manajer@karsa.id", "manajer123").await;
    let budi = cari_karyawan(&app, &admin, "budi.santoso@karsa.id").await;
    let kid = budi["id"].as_i64().unwrap();
    // Manajer boleh mencatat riwayat karier.
    let (s, v) = req(&app, Method::POST, &format!("/api/karyawan/{kid}/karier"), Some(&manajer), Some(json!({
        "tanggal_efektif": "2026-06-01", "jenis": "MUTASI", "dari": "Teknologi", "ke": "Produk", "keterangan": "uji mutasi"
    }))).await;
    assert_eq!(s, StatusCode::OK, "{v}");
    assert_eq!(v["dari"], "Teknologi");
    // SP baru tampil di daftar SP berlaku.
    let (s, sp) = req(&app, Method::POST, &format!("/api/karyawan/{kid}/sp"), Some(&admin), Some(json!({
        "tingkat": "SP2", "tanggal": "2026-12-01", "alasan": "Uji SP", "berlaku_sampai": "2027-06-01"
    }))).await;
    assert_eq!(s, StatusCode::OK, "{sp}");
    assert_eq!(sp["status_tampil"], "BERLAKU");
    let spid = sp["id"].as_i64().unwrap();
    let (s, berlaku) = req(&app, Method::GET, "/api/surat-peringatan/berlaku", Some(&admin), None).await;
    assert_eq!(s, StatusCode::OK);
    assert!(berlaku.as_array().unwrap().iter().any(|x| x["id"].as_i64() == Some(spid)));
    // Dicabut -> hilang dari daftar berlaku; DELETE -> 405.
    let (s, v) = req(&app, Method::PUT, &format!("/api/karyawan/{kid}/sp/{spid}/status"), Some(&admin), Some(json!({ "status": "DICABUT" }))).await;
    assert_eq!(s, StatusCode::OK, "{v}");
    let (s, berlaku) = req(&app, Method::GET, "/api/surat-peringatan/berlaku", Some(&admin), None).await;
    assert_eq!(s, StatusCode::OK);
    assert!(!berlaku.as_array().unwrap().iter().any(|x| x["id"].as_i64() == Some(spid)));
    let (s, _) = req(&app, Method::DELETE, &format!("/api/karyawan/{kid}/sp/{spid}"), Some(&admin), None).await;
    assert_eq!(s, StatusCode::METHOD_NOT_ALLOWED);
}

#[tokio::test]
async fn klaim_berjenjang_dan_masuk_payroll_non_pajak() {
    let app = test_app("klaim_payroll").await;
    let admin = token(&app, "admin@karsa.id", "admin123").await;
    // Karyawan pola Contoh 1 (Rp8jt, TK/0, tanpa komponen/atasan).
    let k = buat_karyawan(&app, &admin, "Uji Klaim", "uji.klaim@karsa.id", 8_000_000, json!({})).await;
    let kid = k["id"].as_i64().unwrap();
    let (s, kategori) = req(&app, Method::GET, "/api/kategori-klaim", Some(&admin), None).await;
    assert_eq!(s, StatusCode::OK);
    let kat = kategori.as_array().unwrap().iter().find(|c| c["nama"] == "Transportasi").unwrap().clone();
    // Klaim tanpa atasan mulai di MENUNGGU_HR; satu persetujuan final.
    let (s, klaim) = req(&app, Method::POST, "/api/klaim", Some(&admin), Some(json!({
        "karyawan_id": kid, "kategori_id": kat["id"], "tanggal": "2027-01-10", "nominal": 300000, "keterangan": "uji klaim"
    }))).await;
    assert_eq!(s, StatusCode::OK, "{klaim}");
    assert_eq!(klaim["status"], "MENUNGGU_HR");
    let klaim_id = klaim["id"].as_i64().unwrap();
    let (s, klaim) = req(&app, Method::PUT, &format!("/api/klaim/{klaim_id}/status"), Some(&admin), Some(json!({ "status": "Disetujui" }))).await;
    assert_eq!(s, StatusCode::OK, "{klaim}");
    assert_eq!(klaim["status"], "Disetujui");
    // Generate periode bulan klaim: reimbursement masuk NON-pajak.
    let (s, _) = req(&app, Method::POST, "/api/payroll/generate", Some(&admin), Some(json!({ "periode": "2027-01" }))).await;
    assert_eq!(s, StatusCode::OK);
    let (s, slips) = req(&app, Method::GET, "/api/payroll?periode=2027-01", Some(&admin), None).await;
    assert_eq!(s, StatusCode::OK);
    let slip = slips.as_array().unwrap().iter().find(|p| p["karyawan_id"].as_i64() == Some(kid)).unwrap();
    // Angka Contoh 1: PPh tetap 121.008; bersih = 7.558.992 + 300.000.
    assert_eq!(slip["pph21"], 121_008, "{slip}");
    assert_eq!(slip["gaji_bersih"], 7_558_992 + 300_000, "{slip}");
    assert!(slip["detail"].as_array().unwrap().iter().any(|d| d["nama"] == "Klaim Transportasi" && d["jumlah"].as_i64() == Some(300_000)), "{slip}");
    // Klaim ter-flag masuk payroll; generate ulang tidak menggandakan
    // (endpoint generate mengembalikan daftar periode; yang dijaga
    // adalah jumlah baris periode & rincian klaim tetap SATU).
    let (s, daftar) = req(&app, Method::GET, &format!("/api/klaim?karyawan_id={kid}"), Some(&admin), None).await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(daftar[0]["masuk_payroll"], true);
    let (s, sebelum) = req(&app, Method::GET, "/api/payroll?periode=2027-01", Some(&admin), None).await;
    assert_eq!(s, StatusCode::OK);
    let jumlah_sebelum = sebelum.as_array().unwrap().len();
    let (s, _) = req(&app, Method::POST, "/api/payroll/generate", Some(&admin), Some(json!({ "periode": "2027-01" }))).await;
    assert_eq!(s, StatusCode::OK);
    let (s, sesudah) = req(&app, Method::GET, "/api/payroll?periode=2027-01", Some(&admin), None).await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(sesudah.as_array().unwrap().len(), jumlah_sebelum, "generate ulang tidak menambah baris");
    let slip2 = sesudah.as_array().unwrap().iter().find(|p| p["karyawan_id"].as_i64() == Some(kid)).unwrap();
    assert_eq!(slip2["detail"].as_array().unwrap().iter().filter(|d| d["nama"] == "Klaim Transportasi").count(), 1, "klaim tetap masuk sekali");
}

#[tokio::test]
async fn kasbon_terpotong_tepat_dan_tidak_ganda() {
    let app = test_app("kasbon_payroll").await;
    let admin = token(&app, "admin@karsa.id", "admin123").await;
    let k = buat_karyawan(&app, &admin, "Uji Kasbon", "uji.kasbon@karsa.id", 8_000_000, json!({})).await;
    let kid = k["id"].as_i64().unwrap();
    let (s, kb) = req(&app, Method::POST, "/api/kasbon", Some(&admin), Some(json!({
        "karyawan_id": kid, "tanggal": "2026-12-20", "nominal": 900000, "cicilan_per_bulan": 300000, "keterangan": "uji kasbon"
    }))).await;
    assert_eq!(s, StatusCode::OK, "{kb}");
    assert_eq!(kb["sisa"], 900_000);
    let kb_id = kb["id"].as_i64().unwrap();
    // Cicilan melebihi nominal ditolak saat buat.
    let (s, e) = req(&app, Method::POST, "/api/kasbon", Some(&admin), Some(json!({
        "karyawan_id": kid, "tanggal": "2026-12-20", "nominal": 100000, "cicilan_per_bulan": 200000
    }))).await;
    assert_eq!(s, StatusCode::BAD_REQUEST);
    assert_format_error(&e);
    // Generate 3 periode: sisa 600rb -> 300rb -> 0 (LUNAS).
    for (periode, sisa_harapan, status_harapan) in [("2027-01", 600_000, "AKTIF"), ("2027-02", 300_000, "AKTIF"), ("2027-03", 0, "LUNAS")] {
        let (s, _) = req(&app, Method::POST, "/api/payroll/generate", Some(&admin), Some(json!({ "periode": periode }))).await;
        assert_eq!(s, StatusCode::OK);
        let (s, daftar) = req(&app, Method::GET, &format!("/api/kasbon?karyawan_id={kid}"), Some(&admin), None).await;
        assert_eq!(s, StatusCode::OK);
        let baris = daftar.as_array().unwrap().iter().find(|x| x["id"].as_i64() == Some(kb_id)).unwrap();
        assert_eq!(baris["sisa"], sisa_harapan, "periode {periode}: {baris}");
        assert_eq!(baris["status"], status_harapan, "periode {periode}");
    }
    // Generate ulang periode yang sama: tidak ada potongan ganda
    // (jumlah baris periode tetap; total terbayar tetap 900rb).
    let (s, sebelum) = req(&app, Method::GET, "/api/payroll?periode=2027-03", Some(&admin), None).await;
    assert_eq!(s, StatusCode::OK);
    let jumlah_sebelum = sebelum.as_array().unwrap().len();
    let (s, _) = req(&app, Method::POST, "/api/payroll/generate", Some(&admin), Some(json!({ "periode": "2027-03" }))).await;
    assert_eq!(s, StatusCode::OK);
    let (s, sesudah) = req(&app, Method::GET, "/api/payroll?periode=2027-03", Some(&admin), None).await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(sesudah.as_array().unwrap().len(), jumlah_sebelum, "generate ulang tidak menambah baris");
    let (s, daftar) = req(&app, Method::GET, &format!("/api/kasbon?karyawan_id={kid}"), Some(&admin), None).await;
    assert_eq!(s, StatusCode::OK);
    let baris = daftar.as_array().unwrap().iter().find(|x| x["id"].as_i64() == Some(kb_id)).unwrap();
    assert_eq!(baris["total_terbayar"], 900_000);
    // Slip memuat baris potongan kasbon.
    let (s, slips) = req(&app, Method::GET, "/api/payroll?periode=2027-01", Some(&admin), None).await;
    assert_eq!(s, StatusCode::OK);
    let slip = slips.as_array().unwrap().iter().find(|p| p["karyawan_id"].as_i64() == Some(kid)).unwrap();
    assert!(slip["detail"].as_array().unwrap().iter().any(|d| d["nama"] == "Potongan Kasbon" && d["jumlah"].as_i64() == Some(300_000)), "{slip}");
}

#[tokio::test]
async fn impor_csv_campuran() {
    let app = test_app("impor").await;
    let admin = token(&app, "admin@karsa.id", "admin123").await;
    let csv = "nama;email;telepon;divisi;jabatan;tanggal_masuk;gaji_pokok;status_ptkp;jenis_kelamin;provinsi;kabupaten_kota;atasan_email\n\
Impor Satu;impor.satu@karsa.id;0812;Operasional;Staf;2026-01-05;6000000;TK/0;L;Jambi;;rani.kusuma@karsa.id\n\
Impor Rusak;bukan-email;0812;Operasional;Staf;2026-01-05;6000000;TK/0;L;Jambi;;\n\
Impor Duplikat;impor.satu@karsa.id;0812;Operasional;Staf;2026-01-05;6000000;TK/0;P;Jambi;;\n";
    let (s, v) = unggah_csv(&app, &admin, csv).await;
    assert_eq!(s, StatusCode::OK, "{v}");
    assert_eq!(v["total"], 3);
    assert_eq!(v["berhasil"], 1);
    assert_eq!(v["gagal"], 2);
    let rincian = v["rincian"].as_array().unwrap();
    assert_eq!(rincian[0]["berhasil"], true);
    assert_eq!(rincian[1]["berhasil"], false);
    assert_eq!(rincian[1]["baris"], 3);
    assert_eq!(rincian[2]["berhasil"], false);
    // Baris valid benar-benar tersimpan dengan atasan terpetakan.
    let satu = cari_karyawan(&app, &admin, "impor.satu@karsa.id").await;
    assert_eq!(satu["jenis_kelamin"], "L");
    assert_eq!(satu["provinsi"], "Jambi");
    assert!(satu["atasan_id"].as_i64().is_some());
    // Template dapat diunduh.
    let (s, _, _) = req_unduh(&app, "/api/karyawan/impor/template", Some(&admin)).await;
    assert_eq!(s, StatusCode::OK);
}

#[tokio::test]
async fn audit_tercatat_dan_khusus_admin() {
    let app = test_app("audit").await;
    let admin = token(&app, "admin@karsa.id", "admin123").await;
    let manajer = token(&app, "manajer@karsa.id", "manajer123").await;
    // Ubah parameter -> tercatat di audit_log.
    let (s, _) = req(&app, Method::PUT, "/api/parameter/bpjs_kes.persen_karyawan", Some(&admin), Some(json!({
        "nilai": "1.5", "alasan": "uji audit ronde pelengkap"
    }))).await;
    assert_eq!(s, StatusCode::OK);
    let (s, rows) = req(&app, Method::GET, "/api/audit?entitas=parameter", Some(&admin), None).await;
    assert_eq!(s, StatusCode::OK);
    assert!(rows.as_array().unwrap().iter().any(|r| r["aksi"] == "UBAH" && r["ringkasan"].as_str().unwrap().contains("bpjs_kes.persen_karyawan")), "{rows}");
    // Pencarian teks menemukan baris yang sama.
    let (s, rows) = req(&app, Method::GET, "/api/audit?cari=uji%20audit", Some(&admin), None).await;
    assert_eq!(s, StatusCode::OK);
    assert!(!rows.as_array().unwrap().is_empty());
    // Manajer tidak boleh membaca audit (403).
    let (s, _) = req(&app, Method::GET, "/api/audit", Some(&manajer), None).await;
    assert_eq!(s, StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn rekap_tahunan_cocok_contoh1() {
    let app = test_app("rekap").await;
    let admin = token(&app, "admin@karsa.id", "admin123").await;
    // Karyawan pola Contoh 1 dokumen: Rp8jt, TK/0, tanpa komponen.
    let k = buat_karyawan(&app, &admin, "Uji Rekap", "uji.rekap@karsa.id", 8_000_000, json!({})).await;
    let kid = k["id"].as_i64().unwrap();
    for bulan in 1..=12u32 {
        let periode = format!("2026-{bulan:02}");
        let (s, _) = req(&app, Method::POST, "/api/payroll/generate", Some(&admin), Some(json!({ "periode": periode }))).await;
        assert_eq!(s, StatusCode::OK, "generate {periode}");
    }
    let (s, rows) = req(&app, Method::GET, "/api/rekap-pajak?tahun=2026", Some(&admin), None).await;
    assert_eq!(s, StatusCode::OK);
    let r = rows.as_array().unwrap().iter().find(|x| x["karyawan_id"].as_i64() == Some(kid)).expect("baris rekap ada").clone();
    // Kriteria Contoh 1: bruto tahunan 96.806.400; PPh setahun
    // 1.754.300 (= 11 x 121.008 + 423.212 Desember); selisih 0.
    assert_eq!(r["total_bruto"], 96_806_400, "{r}");
    assert_eq!(r["pph_terutang"], 1_754_300, "{r}");
    assert_eq!(r["pph_dibayar"], 1_754_300, "{r}");
    assert_eq!(r["selisih"], 0, "{r}");
    assert_eq!(r["sumber_pph"], "REKONSILIASI_DESEMBER");
    assert_eq!(r["jumlah_bulan"], 12);
}

#[tokio::test]
async fn self_service_karyawan_ditegakkan() {
    let app = test_app("self_service").await;
    let admin = token(&app, "admin@karsa.id", "admin123").await;
    let karyawan = token(&app, "karyawan@karsa.id", "karyawan123").await;
    let dewi = cari_karyawan(&app, &admin, "dewi.lestari@karsa.id").await;
    let dewi_id = dewi["id"].as_i64().unwrap();
    let budi = cari_karyawan(&app, &admin, "budi.santoso@karsa.id").await;
    let budi_id = budi["id"].as_i64().unwrap();
    // Mengajukan cuti untuk orang lain -> 403.
    let (s, e) = req(&app, Method::POST, "/api/cuti", Some(&karyawan), Some(json!({
        "karyawan_id": budi_id, "jenis": "Cuti Tahunan",
        "tanggal_mulai": "2027-01-11", "tanggal_selesai": "2027-01-12", "alasan": "uji"
    }))).await;
    assert_eq!(s, StatusCode::FORBIDDEN, "{e}");
    assert_format_error(&e);
    // Untuk diri sendiri -> diterima.
    let (s, v) = req(&app, Method::POST, "/api/cuti", Some(&karyawan), Some(json!({
        "karyawan_id": dewi_id, "jenis": "Cuti Tahunan",
        "tanggal_mulai": "2027-01-11", "tanggal_selesai": "2027-01-12", "alasan": "uji"
    }))).await;
    assert_eq!(s, StatusCode::OK, "{v}");
    // Lembur untuk orang lain -> 403.
    let (s, _) = req(&app, Method::POST, "/api/lembur", Some(&karyawan), Some(json!({
        "karyawan_id": budi_id, "tanggal": "2027-01-11", "jam_mulai": "17:00", "jam_selesai": "19:00",
        "jenis": "HARI_KERJA", "alasan": "uji"
    }))).await;
    assert_eq!(s, StatusCode::FORBIDDEN);
    // Daftar cuti sebagai Karyawan hanya memuat miliknya.
    let (s, rows) = req(&app, Method::GET, "/api/cuti", Some(&karyawan), None).await;
    assert_eq!(s, StatusCode::OK);
    assert!(rows.as_array().unwrap().iter().all(|c| c["karyawan_id"].as_i64() == Some(dewi_id)), "{rows}");
    // Slip saya dapat diakses; slip orang lain 403.
    let (s, _) = req(&app, Method::POST, "/api/payroll/generate", Some(&admin), Some(json!({ "periode": "2027-01" }))).await;
    assert_eq!(s, StatusCode::OK);
    let (s, slips) = req(&app, Method::GET, "/api/payroll/saya", Some(&karyawan), None).await;
    assert_eq!(s, StatusCode::OK);
    assert!(slips.as_array().unwrap().iter().all(|p| p["karyawan_id"].as_i64() == Some(dewi_id)));
    assert!(!slips.as_array().unwrap().is_empty());
    let (s, semua) = req(&app, Method::GET, "/api/payroll?periode=2027-01", Some(&admin), None).await;
    assert_eq!(s, StatusCode::OK);
    let slip_budi = semua.as_array().unwrap().iter().find(|p| p["karyawan_id"].as_i64() == Some(budi_id)).unwrap();
    let (s, _) = req(&app, Method::GET, &format!("/api/payroll/{}", slip_budi["id"]), Some(&karyawan), None).await;
    assert_eq!(s, StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn checkin_lokasi_radius_dan_tanpa_lokasi() {
    let app = test_app("lokasi").await;
    let admin = token(&app, "admin@karsa.id", "admin123").await;
    // Aktifkan fitur lokasi: titik kantor Jakarta + radius 500 m.
    for (kunci, nilai) in [("kantor.lat", "-6.2"), ("kantor.long", "106.8"), ("kantor.radius_meter", "500")] {
        let (s, v) = req(&app, Method::PUT, &format!("/api/parameter/{kunci}"), Some(&admin), Some(json!({
            "nilai": nilai, "alasan": "uji lokasi check-in"
        }))).await;
        assert_eq!(s, StatusCode::OK, "{kunci}: {v}");
    }
    // Koordinat jauh (Bandung) -> LUAR_RADIUS tersimpan.
    let jauh = buat_karyawan(&app, &admin, "Uji Lokasi Jauh", "uji.lokjauh@karsa.id", 6_000_000, json!({})).await;
    let (s, v) = req(&app, Method::POST, "/api/absensi/checkin", Some(&admin), Some(json!({
        "karyawan_id": jauh["id"], "lat": -6.9, "long": 107.6
    }))).await;
    assert_eq!(s, StatusCode::OK, "{v}");
    assert_eq!(v["penanda_lokasi"], "LUAR_RADIUS");
    assert!(v["jarak_meter"].as_f64().unwrap() > 50_000.0);
    // Koordinat dekat kantor -> DALAM_RADIUS.
    let dekat = buat_karyawan(&app, &admin, "Uji Lokasi Dekat", "uji.lokdekat@karsa.id", 6_000_000, json!({})).await;
    let (s, v) = req(&app, Method::POST, "/api/absensi/checkin", Some(&admin), Some(json!({
        "karyawan_id": dekat["id"], "lat": -6.2005, "long": 106.8005
    }))).await;
    assert_eq!(s, StatusCode::OK, "{v}");
    assert_eq!(v["penanda_lokasi"], "DALAM_RADIUS");
    // Tanpa koordinat -> check-in tetap berhasil, TANPA_LOKASI.
    let tanpa = buat_karyawan(&app, &admin, "Uji Tanpa Lokasi", "uji.tanpalok@karsa.id", 6_000_000, json!({})).await;
    let (s, v) = req(&app, Method::POST, "/api/absensi/checkin", Some(&admin), Some(json!({
        "karyawan_id": tanpa["id"]
    }))).await;
    assert_eq!(s, StatusCode::OK, "{v}");
    assert_eq!(v["penanda_lokasi"], "TANPA_LOKASI");
}

// ---------- Ronde perluasan: THR, pesangon, pelatihan, PDP, cabang ----------

#[tokio::test]
async fn thr_jadwal_prorata_dan_masuk_payroll() {
    let app = test_app("thr_payroll").await;
    let admin = token(&app, "admin@karsa.id", "admin123").await;
    // Masuk 2026-08-10; jadwal bayar 2027-04-10 -> masa kerja 8 bulan.
    let k = buat_karyawan(&app, &admin, "Uji THR", "uji.thr@karsa.id", 8_000_000, json!({ "tanggal_masuk": "2026-08-10" })).await;
    let kid = k["id"].as_i64().unwrap();
    // Buat jadwal THR 2027.
    let (s, j) = req(&app, Method::POST, "/api/thr", Some(&admin), Some(json!({
        "tahun": 2027, "tanggal_bayar": "2027-04-10", "keterangan": "THR uji"
    }))).await;
    assert_eq!(s, StatusCode::OK, "{j}");
    assert_eq!(j["status"], "RENCANA");
    let jid = j["id"].as_i64().unwrap();
    // Tahun ganda -> 409.
    let (s, _) = req(&app, Method::POST, "/api/thr", Some(&admin), Some(json!({
        "tahun": 2027, "tanggal_bayar": "2027-04-11"
    }))).await;
    assert_eq!(s, StatusCode::CONFLICT);
    // Penerima: prorata 8/12 x 8.000.000 = 5.333.333 (kriteria prototipe).
    let (s, penerima) = req(&app, Method::GET, &format!("/api/thr/{jid}/penerima"), Some(&admin), None).await;
    assert_eq!(s, StatusCode::OK);
    let p = penerima.as_array().unwrap().iter().find(|x| x["karyawan_id"].as_i64() == Some(kid)).unwrap();
    assert_eq!(p["masa_kerja_bulan"], 8, "{p}");
    assert_eq!(p["upah_sebulan"], 8_000_000);
    assert_eq!(p["nominal"], 5_333_333, "{p}");
    // Tandai TERBAYAR; hitung ulang sesudahnya ditolak.
    let (s, j) = req(&app, Method::PUT, &format!("/api/thr/{jid}/status"), Some(&admin), Some(json!({ "status": "TERBAYAR" }))).await;
    assert_eq!(s, StatusCode::OK, "{j}");
    let (s, _) = req(&app, Method::POST, &format!("/api/thr/{jid}/hitung-ulang"), Some(&admin), Some(json!({}))).await;
    assert_eq!(s, StatusCode::BAD_REQUEST);
    // Generate payroll bulan bayar: THR masuk sebagai kena pajak.
    let (s, _) = req(&app, Method::POST, "/api/payroll/generate", Some(&admin), Some(json!({ "periode": "2027-04" }))).await;
    assert_eq!(s, StatusCode::OK);
    let (s, slips) = req(&app, Method::GET, "/api/payroll?periode=2027-04", Some(&admin), None).await;
    assert_eq!(s, StatusCode::OK);
    let slip = slips.as_array().unwrap().iter().find(|x| x["karyawan_id"].as_i64() == Some(kid)).unwrap();
    assert_eq!(slip["bruto_pajak"], 8_067_200 + 5_333_333, "{slip}");
    assert!(slip["detail"].as_array().unwrap().iter().any(|d| d["nama"] == "THR 2027" && d["jumlah"].as_i64() == Some(5_333_333)), "{slip}");
    // Penerima tertandai payroll_id.
    let (s, penerima) = req(&app, Method::GET, &format!("/api/thr/{jid}/penerima"), Some(&admin), None).await;
    assert_eq!(s, StatusCode::OK);
    let p = penerima.as_array().unwrap().iter().find(|x| x["karyawan_id"].as_i64() == Some(kid)).unwrap();
    assert!(p["payroll_id"].as_i64().is_some(), "{p}");
}

#[tokio::test]
async fn pesangon_hitung_simpan_dan_referensi() {
    let app = test_app("pesangon").await;
    let admin = token(&app, "admin@karsa.id", "admin123").await;
    // Referensi PP 35/2021 ter-seed sebagai data.
    let (s, r) = req(&app, Method::GET, "/api/pesangon/referensi", Some(&admin), None).await;
    assert_eq!(s, StatusCode::OK, "{r}");
    assert_eq!(r["band_pesangon"].as_array().unwrap().len(), 9);
    assert_eq!(r["band_upmk"].as_array().unwrap().len(), 9);
    assert!(r["alasan"].as_array().unwrap().iter().any(|a| a["kode"] == "TUTUP_BUKAN_KERUGIAN"));
    // Karyawan masuk 2021-09-09, gaji 8 jt; PHK 2026-12-09 ->
    // masa 63 bulan: pesangon 6 bln x 1 x 8jt = 48jt; UPMK 2 bln
    // x 1 x 8jt = 16jt; total 64jt (kasus terdokumentasi).
    let k = buat_karyawan(&app, &admin, "Uji Pesangon", "uji.pesangon@karsa.id", 8_000_000, json!({ "tanggal_masuk": "2021-09-09" })).await;
    let kid = k["id"].as_i64().unwrap();
    let input = json!({ "karyawan_id": kid, "tanggal_phk": "2026-12-09", "alasan_kode": "TUTUP_BUKAN_KERUGIAN", "penggantian_hak": 0 });
    let (s, h) = req(&app, Method::POST, "/api/pesangon/hitung", Some(&admin), Some(input.clone())).await;
    assert_eq!(s, StatusCode::OK, "{h}");
    assert_eq!(h["masa_kerja_bulan"], 63);
    assert_eq!(h["bulan_pesangon"], 6);
    assert_eq!(h["nominal_pesangon"], 48_000_000);
    assert_eq!(h["bulan_upmk"], 2);
    assert_eq!(h["nominal_upmk"], 16_000_000);
    assert_eq!(h["total"], 64_000_000);
    // Simpan catatan -> RENCANA; lalu TERBAYAR.
    let (s, c) = req(&app, Method::POST, "/api/pesangon", Some(&admin), Some(input)).await;
    assert_eq!(s, StatusCode::OK, "{c}");
    assert_eq!(c["status"], "RENCANA");
    assert_eq!(c["total"], 64_000_000);
    let cid = c["id"].as_i64().unwrap();
    let (s, c) = req(&app, Method::PUT, &format!("/api/pesangon/{cid}/status"), Some(&admin), Some(json!({ "status": "TERBAYAR" }))).await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(c["status"], "TERBAYAR");
    // Alasan tidak dikenal -> 400.
    let (s, e) = req(&app, Method::POST, "/api/pesangon/hitung", Some(&admin), Some(json!({
        "karyawan_id": kid, "tanggal_phk": "2026-12-09", "alasan_kode": "NGAWUR"
    }))).await;
    assert_eq!(s, StatusCode::BAD_REQUEST);
    assert_format_error(&e);
}

#[tokio::test]
async fn pelatihan_status_dan_sertifikat() {
    let app = test_app("pelatihan").await;
    let admin = token(&app, "admin@karsa.id", "admin123").await;
    let dewi = cari_karyawan(&app, &admin, "dewi.lestari@karsa.id").await;
    let kid = dewi["id"].as_i64().unwrap();
    let today = chrono::Local::now().date_naive();
    let fmt = |d: chrono::NaiveDate| d.format("%Y-%m-%d").to_string();
    let mk = |nama: &str, berlaku: Option<chrono::NaiveDate>| json!({
        "karyawan_id": kid, "nama_pelatihan": nama, "penyelenggara": "Lembaga Uji",
        "tanggal_mulai": fmt(today - chrono::Duration::days(10)), "tanggal_selesai": fmt(today - chrono::Duration::days(9)),
        "berlaku_sampai": berlaku.map(fmt)
    });
    // +30 hari -> MENDEKATI_KEDALUWARSA; +400 -> AKTIF; kemarin -> KEDALUWARSA.
    let (s, p1) = req(&app, Method::POST, "/api/pelatihan", Some(&admin), Some(mk("Sertifikasi Uji Dekat", Some(today + chrono::Duration::days(30))))).await;
    assert_eq!(s, StatusCode::OK, "{p1}");
    assert_eq!(p1["status_sertifikat"], "MENDEKATI_KEDALUWARSA");
    let (s, p2) = req(&app, Method::POST, "/api/pelatihan", Some(&admin), Some(mk("Sertifikasi Uji Lama", Some(today + chrono::Duration::days(400))))).await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(p2["status_sertifikat"], "AKTIF");
    let (s, p3) = req(&app, Method::POST, "/api/pelatihan", Some(&admin), Some(mk("Sertifikasi Uji Lewat", Some(today - chrono::Duration::days(1))))).await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(p3["status_sertifikat"], "KEDALUWARSA");
    // Unggah sertifikat PDF lewat sistem dokumen (pemilik PELATIHAN).
    let p1id = p1["id"].as_i64().unwrap();
    let pdf: &[u8] = b"%PDF-1.4 sertifikat uji";
    let (s, d) = unggah_dok(&app, &format!("/api/pelatihan/{p1id}/dokumen"), Some(&admin), "Sertifikat", "sertifikat.pdf", pdf).await;
    assert_eq!(s, StatusCode::OK, "{d}");
    // Dashboard memuat widget sertifikat mendekati kedaluwarsa.
    let (s, dash) = req(&app, Method::GET, "/api/dashboard", Some(&admin), None).await;
    assert_eq!(s, StatusCode::OK);
    assert!(dash["sertifikat_mendekati"].as_array().unwrap().iter().any(|x| x["nama_pelatihan"] == "Sertifikasi Uji Dekat"), "{}", dash["sertifikat_mendekati"]);
}

#[tokio::test]
async fn pdp_alur_dan_khusus_admin() {
    let app = test_app("pdp").await;
    let admin = token(&app, "admin@karsa.id", "admin123").await;
    let manajer = token(&app, "manajer@karsa.id", "manajer123").await;
    // Manajer ditolak (khusus Admin HR).
    let (s, _) = req(&app, Method::GET, "/api/pdp", Some(&manajer), None).await;
    assert_eq!(s, StatusCode::FORBIDDEN);
    let (s, p) = req(&app, Method::POST, "/api/pdp", Some(&admin), Some(json!({
        "subjek_nama": "Subjek Uji PDP", "jenis": "PENGHAPUSAN", "tanggal": "2026-12-09", "keterangan": "uji pdp"
    }))).await;
    assert_eq!(s, StatusCode::OK, "{p}");
    assert_eq!(p["status"], "MENUNGGU");
    let pid = p["id"].as_i64().unwrap();
    // DIPROSES: penangan ter-snapshot dari akun pemroses.
    let (s, p) = req(&app, Method::PUT, &format!("/api/pdp/{pid}/status"), Some(&admin), Some(json!({ "status": "DIPROSES" }))).await;
    assert_eq!(s, StatusCode::OK, "{p}");
    assert!(p["ditangani_oleh"].as_str().map(|n| !n.is_empty()).unwrap_or(false), "{p}");
    // SELESAI: tanggal_selesai terisi hari ini. (Data inti karyawan
    // TIDAK ikut terhapus — status hanya mencatat proses.)
    let (s, p) = req(&app, Method::PUT, &format!("/api/pdp/{pid}/status"), Some(&admin), Some(json!({ "status": "SELESAI" }))).await;
    assert_eq!(s, StatusCode::OK);
    let today = chrono::Local::now().format("%Y-%m-%d").to_string();
    assert_eq!(p["tanggal_selesai"], today);
    // Jenis tidak sah -> 400.
    let (s, e) = req(&app, Method::POST, "/api/pdp", Some(&admin), Some(json!({
        "subjek_nama": "X", "jenis": "NGAWUR", "tanggal": "2026-12-09"
    }))).await;
    assert_eq!(s, StatusCode::BAD_REQUEST);
    assert_format_error(&e);
}

#[tokio::test]
async fn cabang_crud_filter_dan_dashboard() {
    let app = test_app("cabang").await;
    let admin = token(&app, "admin@karsa.id", "admin123").await;
    let manajer = token(&app, "manajer@karsa.id", "manajer123").await;
    // CRUD khusus Admin HR.
    let (s, _) = req(&app, Method::POST, "/api/cabang", Some(&manajer), Some(json!({ "nama": "Cabang Uji", "kota": "Uji" }))).await;
    assert_eq!(s, StatusCode::FORBIDDEN);
    let (s, c) = req(&app, Method::POST, "/api/cabang", Some(&admin), Some(json!({
        "nama": "Cabang Uji", "kota": "Kota Uji", "alamat": "Jl. Uji No. 1"
    }))).await;
    assert_eq!(s, StatusCode::OK, "{c}");
    let cid = c["id"].as_i64().unwrap();
    // Karyawan di cabang itu; filter daftar bekerja.
    let k = buat_karyawan(&app, &admin, "Uji Cabang", "uji.cabang@karsa.id", 6_000_000, json!({ "cabang_id": cid })).await;
    assert_eq!(k["cabang_id"].as_i64(), Some(cid));
    let (s, v) = req(&app, Method::GET, &format!("/api/karyawan?cabang_id={cid}"), Some(&admin), None).await;
    assert_eq!(s, StatusCode::OK);
    assert!(v.as_array().unwrap().iter().any(|x| x["email"] == "uji.cabang@karsa.id"));
    assert!(v.as_array().unwrap().iter().all(|x| x["cabang_id"].as_i64() == Some(cid)));
    // Cabang tidak dikenal -> 404 saat buat karyawan.
    let (s, _) = req(&app, Method::POST, "/api/karyawan", Some(&admin), Some(json!({
        "nama": "Uji Cabang X", "email": "uji.cabangx@karsa.id", "divisi": "Operasional", "jabatan": "Staf",
        "tanggal_masuk": "2026-01-05", "gaji_pokok": 6000000, "cabang_id": 999999
    }))).await;
    assert_eq!(s, StatusCode::NOT_FOUND);
    // Dashboard: hitungan per cabang memuat cabang uji (>= 1).
    let (s, dash) = req(&app, Method::GET, "/api/dashboard", Some(&admin), None).await;
    assert_eq!(s, StatusCode::OK);
    let baris = dash["per_cabang"].as_array().unwrap().iter().find(|x| x["nama"] == "Cabang Uji").cloned().expect("per_cabang memuat Cabang Uji");
    assert!(baris["jumlah"].as_i64().unwrap() >= 1, "{baris}");
    // Nonaktifkan cabang (bukan hapus): DELETE -> 405.
    let (s, _) = req(&app, Method::DELETE, &format!("/api/cabang/{cid}"), Some(&admin), None).await;
    assert_eq!(s, StatusCode::BAD_REQUEST);
    let (s, c) = req(&app, Method::PUT, &format!("/api/cabang/{cid}/status"), Some(&admin), Some(json!({ "aktif": false }))).await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(c["aktif"], false);
}

// ---------- Absensi online foto + GPS (migrasi 023) ----------

/// Berkas JPEG uji: magic bytes FF D8 FF + isi JFIF minimal
/// (deteksi tipe backend memang dari magic bytes).
fn jpeg_uji() -> Vec<u8> {
    vec![0xFF, 0xD8, 0xFF, 0xE0, 0x00, 0x10, b'J', b'F', b'I', b'F',
         0x00, 0x01, 0x01, 0x00, 0x00, 0x01, 0x00, 0x01, 0x00, 0x00, 0xFF, 0xD9]
}
fn png_uji() -> Vec<u8> {
    vec![0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D]
}

enum BagianForm {
    Teks(&'static str, String),
    Berkas(&'static str, &'static str, &'static str, Vec<u8>),
}

/// Kirim multipart/form-data mentah (untuk endpoint absensi online).
async fn req_multipart(app: &Router, uri: &str, token: Option<&str>, bagian: Vec<BagianForm>) -> (StatusCode, Value) {
    let boundary = "----karsa-test-boundary-023";
    let mut body: Vec<u8> = Vec::new();
    for b in &bagian {
        body.extend_from_slice(format!("--{boundary}\r\n").as_bytes());
        match b {
            BagianForm::Teks(nama, nilai) => {
                body.extend_from_slice(format!("Content-Disposition: form-data; name=\"{nama}\"\r\n\r\n{nilai}\r\n").as_bytes());
            }
            BagianForm::Berkas(nama, nama_file, tipe, isi) => {
                body.extend_from_slice(format!("Content-Disposition: form-data; name=\"{nama}\"; filename=\"{nama_file}\"\r\nContent-Type: {tipe}\r\n\r\n").as_bytes());
                body.extend_from_slice(isi);
                body.extend_from_slice(b"\r\n");
            }
        }
    }
    body.extend_from_slice(format!("--{boundary}--\r\n").as_bytes());
    let mut b = Request::builder().method(Method::POST).uri(uri);
    if let Some(t) = token { b = b.header(header::AUTHORIZATION, format!("Bearer {t}")); }
    let req = b.header(header::CONTENT_TYPE, format!("multipart/form-data; boundary={boundary}"))
        .body(Body::from(body)).unwrap();
    let resp = app.clone().oneshot(req).await.unwrap();
    let status = resp.status();
    let bytes = axum::body::to_bytes(resp.into_body(), usize::MAX).await.unwrap();
    (status, serde_json::from_slice(&bytes).unwrap_or(Value::Null))
}

/// GET biner mentah (untuk endpoint foto absensi).
async fn req_bytes(app: &Router, uri: &str, token: Option<&str>) -> (StatusCode, Vec<u8>, String) {
    let mut b = Request::builder().method(Method::GET).uri(uri);
    if let Some(t) = token { b = b.header(header::AUTHORIZATION, format!("Bearer {t}")); }
    let resp = app.clone().oneshot(b.body(Body::empty()).unwrap()).await.unwrap();
    let status = resp.status();
    let ct = resp.headers().get(header::CONTENT_TYPE).and_then(|v| v.to_str().ok()).unwrap_or("").to_string();
    let bytes = axum::body::to_bytes(resp.into_body(), usize::MAX).await.unwrap();
    (status, bytes.to_vec(), ct)
}

/// Buat akun login peran Karyawan yang tertaut ke karyawan tertentu.
async fn buat_akun_karyawan(app: &Router, admin: &str, karyawan_id: i64, nama: &str, email: &str) -> String {
    let (s, v) = req(app, Method::POST, "/api/pengguna", Some(admin), Some(json!({
        "nama": nama, "email": email, "password": "sandiuat123", "peran": "Karyawan", "karyawan_id": karyawan_id
    }))).await;
    assert_eq!(s, StatusCode::OK, "{v}");
    token(app, email, "sandiuat123").await
}

async fn aktifkan_lokasi_kantor(app: &Router, admin: &str) {
    for (kunci, nilai) in [("kantor.lat", "-6.2"), ("kantor.long", "106.8"), ("kantor.radius_meter", "500")] {
        let (s, v) = req(app, Method::PUT, &format!("/api/parameter/{kunci}"), Some(admin), Some(json!({
            "nilai": nilai, "alasan": "uji absensi online"
        }))).await;
        assert_eq!(s, StatusCode::OK, "{kunci}: {v}");
    }
}

#[tokio::test]
async fn absensi_online_alur_penuh_foto_dan_gps() {
    let app = test_app("absen_online").await;
    let admin = token(&app, "admin@karsa.id", "admin123").await;
    aktifkan_lokasi_kantor(&app, &admin).await;
    let kary = token(&app, "karyawan@karsa.id", "karyawan123").await;
    let (s, me) = req(&app, Method::GET, "/api/auth/me", Some(&kary), None).await;
    assert_eq!(s, StatusCode::OK);
    let dewi_id = me["karyawan_id"].as_i64().unwrap();

    // Absen MASUK online: foto JPEG + koordinat jauh (Bandung) +
    // field karyawan_id orang lain yang WAJIB diabaikan server.
    let (s, v) = req_multipart(&app, "/api/absensi/masuk-online", Some(&kary), vec![
        BagianForm::Berkas("foto", "masuk.jpg", "image/jpeg", jpeg_uji()),
        BagianForm::Teks("lat", "-6.9".into()),
        BagianForm::Teks("long", "107.6".into()),
        BagianForm::Teks("karyawan_id", "1".into()),
    ]).await;
    assert_eq!(s, StatusCode::OK, "{v}");
    assert_eq!(v["karyawan_id"].as_i64(), Some(dewi_id), "baris selalu milik pemanggil: {v}");
    assert!(v["jam_masuk"].as_str().is_some_and(|j| !j.is_empty()), "{v}");
    assert_eq!(v["penanda_lokasi"], "LUAR_RADIUS", "{v}");
    let url_foto = v["foto_masuk_url"].as_str().unwrap().to_string();
    assert!(url_foto.contains("/foto/masuk"), "{url_foto}");

    // Foto benar-benar tersimpan & dapat diambil Admin (200, bytes sama).
    let (s, bytes, ct) = req_bytes(&app, &format!("/api{url_foto}"), Some(&admin)).await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(bytes, jpeg_uji());
    assert!(ct.contains("image/jpeg"), "{ct}");
    // Pemilik sendiri boleh mengambil fotonya.
    let (s, _, _) = req_bytes(&app, &format!("/api{url_foto}"), Some(&kary)).await;
    assert_eq!(s, StatusCode::OK);
    // Karyawan LAIN ditolak 403.
    let lain = buat_karyawan(&app, &admin, "Uji Absen Lain", "uji.absenlain@karsa.id", 6_000_000, json!({})).await;
    let token_lain = buat_akun_karyawan(&app, &admin, lain["id"].as_i64().unwrap(), "Uji Absen Lain", "uji.absenlain@karsa.id").await;
    let (s, _, _) = req_bytes(&app, &format!("/api{url_foto}"), Some(&token_lain)).await;
    assert_eq!(s, StatusCode::FORBIDDEN);

    // Duplikat absen masuk -> 409 CONFLICT format tunggal.
    let (s, e) = req_multipart(&app, "/api/absensi/masuk-online", Some(&kary), vec![
        BagianForm::Berkas("foto", "lagi.jpg", "image/jpeg", jpeg_uji()),
    ]).await;
    assert_eq!(s, StatusCode::CONFLICT, "{e}");
    assert_format_error(&e);

    // Absen KELUAR tanpa foto saat foto wajib -> 400.
    let (s, e) = req_multipart(&app, "/api/absensi/keluar-online", Some(&kary), vec![]).await;
    assert_eq!(s, StatusCode::BAD_REQUEST, "{e}");
    assert_format_error(&e);
    // Absen KELUAR dengan foto PNG -> tersimpan, baris lengkap.
    let (s, v) = req_multipart(&app, "/api/absensi/keluar-online", Some(&kary), vec![
        BagianForm::Berkas("foto", "keluar.png", "image/png", png_uji()),
    ]).await;
    assert_eq!(s, StatusCode::OK, "{v}");
    assert!(v["jam_keluar"].as_str().is_some_and(|j| !j.is_empty()), "{v}");
    assert!(v["foto_keluar_url"].as_str().is_some(), "{v}");
    // Absen keluar ganda -> 409.
    let (s, _) = req_multipart(&app, "/api/absensi/keluar-online", Some(&kary), vec![
        BagianForm::Berkas("foto", "keluar2.png", "image/png", png_uji()),
    ]).await;
    assert_eq!(s, StatusCode::CONFLICT);
}

#[tokio::test]
async fn absensi_online_validasi_penolakan_dan_atasan() {
    let app = test_app("absen_online_tolak").await;
    let admin = token(&app, "admin@karsa.id", "admin123").await;
    let segar = buat_karyawan(&app, &admin, "Uji Absen Segar", "uji.absensegar@karsa.id", 6_000_000, json!({})).await;
    let tseg = buat_akun_karyawan(&app, &admin, segar["id"].as_i64().unwrap(), "Uji Absen Segar", "uji.absensegar@karsa.id").await;

    // Foto bukan gambar -> 415 UNSUPPORTED_MEDIA_TYPE.
    let (s, e) = req_multipart(&app, "/api/absensi/masuk-online", Some(&tseg), vec![
        BagianForm::Berkas("foto", "teks.txt", "text/plain", b"bukan gambar sama sekali".to_vec()),
    ]).await;
    assert_eq!(s, StatusCode::UNSUPPORTED_MEDIA_TYPE, "{e}");
    assert_format_error(&e);
    // Tanpa foto saat wajib -> 400.
    let (s, e) = req_multipart(&app, "/api/absensi/masuk-online", Some(&tseg), vec![]).await;
    assert_eq!(s, StatusCode::BAD_REQUEST, "{e}");
    assert_format_error(&e);
    // Keluar sebelum masuk -> ditolak 404.
    let (s, e) = req_multipart(&app, "/api/absensi/keluar-online", Some(&tseg), vec![
        BagianForm::Berkas("foto", "k.jpg", "image/jpeg", jpeg_uji()),
    ]).await;
    assert_eq!(s, StatusCode::NOT_FOUND, "{e}");
    assert_format_error(&e);
    // Admin HR memakai endpoint online -> 403 (bukan self-service).
    let (s, e) = req_multipart(&app, "/api/absensi/masuk-online", Some(&admin), vec![
        BagianForm::Berkas("foto", "a.jpg", "image/jpeg", jpeg_uji()),
    ]).await;
    assert_eq!(s, StatusCode::FORBIDDEN, "{e}");
    assert_format_error(&e);

    // Tanpa koordinat (fitur lokasi aktif) -> TANPA_LOKASI, diterima.
    aktifkan_lokasi_kantor(&app, &admin).await;
    let (s, v) = req_multipart(&app, "/api/absensi/masuk-online", Some(&tseg), vec![
        BagianForm::Berkas("foto", "m.jpg", "image/jpeg", jpeg_uji()),
    ]).await;
    assert_eq!(s, StatusCode::OK, "{v}");
    assert_eq!(v["penanda_lokasi"], "TANPA_LOKASI", "{v}");
    let url_foto = v["foto_masuk_url"].as_str().unwrap().to_string();

    // Atasan langsung (akun Karyawan milik atasan karyawan ini)
    // boleh melihat foto bawahannya.
    let atasan = buat_karyawan(&app, &admin, "Uji Atasan Absen", "uji.atasanabsen@karsa.id", 7_000_000, json!({})).await;
    let bawahan = buat_karyawan(&app, &admin, "Uji Bawahan Absen", "uji.bawahanabsen@karsa.id", 6_000_000,
        json!({ "atasan_id": atasan["id"] })).await;
    let tbaw = buat_akun_karyawan(&app, &admin, bawahan["id"].as_i64().unwrap(), "Uji Bawahan Absen", "uji.bawahanabsen@karsa.id").await;
    let tats = buat_akun_karyawan(&app, &admin, atasan["id"].as_i64().unwrap(), "Uji Atasan Absen", "uji.atasanabsen@karsa.id").await;
    let (s, v) = req_multipart(&app, "/api/absensi/masuk-online", Some(&tbaw), vec![
        BagianForm::Berkas("foto", "b.jpg", "image/jpeg", jpeg_uji()),
    ]).await;
    assert_eq!(s, StatusCode::OK, "{v}");
    let url_bawahan = v["foto_masuk_url"].as_str().unwrap().to_string();
    let (s, _, _) = req_bytes(&app, &format!("/api{url_bawahan}"), Some(&tats)).await;
    assert_eq!(s, StatusCode::OK, "atasan harus boleh melihat foto bawahan");
    // ...tetapi karyawan tanpa relasi tetap 403 untuk foto segar tadi.
    let (s, _, _) = req_bytes(&app, &format!("/api{url_foto}"), Some(&tats)).await;
    assert_eq!(s, StatusCode::FORBIDDEN);

    // Karyawan Nonaktif -> absen online ditolak 400.
    let nonaktif = buat_karyawan(&app, &admin, "Uji Absen Nonaktif", "uji.absennonaktif@karsa.id", 6_000_000,
        json!({ "status": "Nonaktif" })).await;
    let tnon = buat_akun_karyawan(&app, &admin, nonaktif["id"].as_i64().unwrap(), "Uji Absen Nonaktif", "uji.absennonaktif@karsa.id").await;
    let (s, e) = req_multipart(&app, "/api/absensi/masuk-online", Some(&tnon), vec![
        BagianForm::Berkas("foto", "n.jpg", "image/jpeg", jpeg_uji()),
    ]).await;
    assert_eq!(s, StatusCode::BAD_REQUEST, "{e}");
    assert_format_error(&e);
}

#[tokio::test]
async fn absensi_online_saat_foto_tidak_wajib() {
    let app = test_app("absen_online_opsional").await;
    let admin = token(&app, "admin@karsa.id", "admin123").await;
    // Admin HR mematikan parameter absensi.foto_wajib.
    let (s, v) = req(&app, Method::PUT, "/api/parameter/absensi.foto_wajib", Some(&admin), Some(json!({
        "nilai": "0", "alasan": "uji perangkat tanpa kamera"
    }))).await;
    assert_eq!(s, StatusCode::OK, "{v}");
    assert_eq!(v["nilai"], "0");
    // Masuk & keluar online TANPA foto diterima; URL foto kosong.
    let kary = token(&app, "karyawan@karsa.id", "karyawan123").await;
    let (s, v) = req_multipart(&app, "/api/absensi/masuk-online", Some(&kary), vec![]).await;
    assert_eq!(s, StatusCode::OK, "{v}");
    assert!(v["jam_masuk"].as_str().is_some_and(|j| !j.is_empty()), "{v}");
    assert!(v["foto_masuk_url"].is_null(), "{v}");
    let (s, v) = req_multipart(&app, "/api/absensi/keluar-online", Some(&kary), vec![]).await;
    assert_eq!(s, StatusCode::OK, "{v}");
    assert!(v["jam_keluar"].as_str().is_some_and(|j| !j.is_empty()), "{v}");
    assert!(v["foto_keluar_url"].is_null(), "{v}");
}

// =====================================================================
// RONDE ATURAN LEMBUR + REKAP ABSENSI (migrasi 024): mode
// PERINTAH/PENGAJUAN/HIBRIDA + perintah lembur (SPL), realisasi &
// durasi dibayar (minimum/pembulatan), batas jam & hari pengajuan,
// flag lembur hari libur, rekap periode telat & tidak hadir.
// =====================================================================

/// Seperti test_app tetapi juga mengembalikan URL database agar
/// tes dapat menanam baris absensi historis lewat Repository
/// (tidak ada API untuk membuat absensi tanggal lampau).
async fn test_app_url(name: &str) -> (Router, String) {
    let upload_dir = std::env::temp_dir().join(format!("karsa-upload-test-{}", std::process::id()));
    std::env::set_var("UPLOAD_DIR", upload_dir.display().to_string());
    let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
    if std::env::var("KARSA_TEST_BACKEND").as_deref() == Ok("mysql") {
        let base = std::env::var("KARSA_TEST_MYSQL_BASE")
            .expect("KARSA_TEST_MYSQL_BASE wajib diset saat KARSA_TEST_BACKEND=mysql");
        let db_name = format!("karsa_test_{}_{}_{}", name, std::process::id(), nanos);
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
        let app = init_app(&url, "test-secret".to_string()).await;
        return (app, url);
    }
    let unique = format!("karsa_test_{}_{}_{}.db", name, std::process::id(), nanos);
    let path = std::env::temp_dir().join(unique);
    let url = format!("sqlite://{}?mode=rwc", path.display());
    let app = init_app(&url, "test-secret".to_string()).await;
    (app, url)
}

/// Ambil respons sebagai TEKS mentah (untuk ekspor CSV).
async fn req_teks(app: &Router, uri: &str, token: Option<&str>) -> (StatusCode, String) {
    let mut b = Request::builder().method(Method::GET).uri(uri);
    if let Some(t) = token { b = b.header(header::AUTHORIZATION, format!("Bearer {t}")); }
    let resp = app.clone().oneshot(b.body(Body::empty()).unwrap()).await.unwrap();
    let status = resp.status();
    let bytes = axum::body::to_bytes(resp.into_body(), usize::MAX).await.unwrap();
    (status, String::from_utf8_lossy(&bytes).to_string())
}

/// Ubah satu parameter sebagai Admin HR dengan berlaku surut agar
/// efektif untuk tanggal-tanggal lembur uji (2026-12).
async fn set_parameter(app: &Router, admin: &str, kunci: &str, nilai: &str) {
    let (s, v) = req(app, Method::PUT, &format!("/api/parameter/{kunci}"), Some(admin), Some(json!({
        "nilai": nilai, "berlaku_mulai": "2024-01-01", "alasan": "uji aturan lembur" }))).await;
    assert_eq!(s, StatusCode::OK, "set {kunci}={nilai}: {v}");
}

#[tokio::test]
async fn aturan_lembur_mode_perintah_dan_spl() {
    let app = test_app("mode_perintah").await;
    let admin = token(&app, "admin@karsa.id", "admin123").await;
    let manajer = token(&app, "manajer@karsa.id", "manajer123").await;
    let kary = token(&app, "karyawan@karsa.id", "karyawan123").await;

    // Karyawan baru tanpa perintah apa pun.
    let k = buat_karyawan(&app, &admin, "Spl Orang", "spl.orang@karsa.id", 8_650_000, json!({})).await;
    let kid = k["id"].as_i64().unwrap();

    // Mode bawaan PENGAJUAN: tanpa perintah tetap diterima.
    let (s, l) = req(&app, Method::POST, "/api/lembur", Some(&admin), Some(json!({
        "karyawan_id": kid, "tanggal": "2026-12-07", "jam_mulai": "17:00", "jam_selesai": "19:00",
        "jenis": "HARI_KERJA", "alasan": "Mode pengajuan" }))).await;
    assert_eq!(s, StatusCode::OK, "{l}");
    assert!(l["perintah_id"].is_null(), "{l}");
    assert_eq!(l["durasi_rencana_menit"], 120);
    assert_eq!(l["durasi_dibayar_menit"], 120);

    // Ganti mode menjadi PERINTAH (parameter teks berversi).
    set_parameter(&app, &admin, "lembur.mode", "PERINTAH").await;
    let (s, v) = req(&app, Method::GET, "/api/parameter", Some(&admin), None).await;
    assert_eq!(s, StatusCode::OK);
    let mode = v.as_array().unwrap().iter().find(|r| r["kunci"] == "lembur.mode").expect("parameter mode ada");
    assert_eq!(mode["nilai"], "PERINTAH");
    assert_eq!(mode["jenis"], "KEBIJAKAN");

    // Tanpa perintah aktif -> 400 dengan pesan jelas.
    let (s, v) = req(&app, Method::POST, "/api/lembur", Some(&admin), Some(json!({
        "karyawan_id": kid, "tanggal": "2026-12-08", "jam_mulai": "17:00", "jam_selesai": "19:00",
        "jenis": "HARI_KERJA", "alasan": "Tanpa SPL" }))).await;
    assert_eq!(s, StatusCode::BAD_REQUEST, "{v}");
    assert_format_error(&v);
    assert!(v["error"]["message"].as_str().unwrap().contains("tidak ada perintah lembur"), "{v}");

    // Karyawan biasa tidak boleh membuat perintah; Admin boleh.
    let (s, v) = req(&app, Method::POST, "/api/perintah-lembur", Some(&kary), Some(json!({
        "karyawan_id": kid, "tanggal": "2026-12-08", "jam_mulai": "17:00", "jam_selesai": "20:00",
        "tugas": "Tutup buku" }))).await;
    assert_eq!(s, StatusCode::FORBIDDEN, "{v}");
    let (s, p) = req(&app, Method::POST, "/api/perintah-lembur", Some(&admin), Some(json!({
        "karyawan_id": kid, "tanggal": "2026-12-08", "jam_mulai": "17:00", "jam_selesai": "20:00",
        "tugas": "Tutup buku akhir tahun" }))).await;
    assert_eq!(s, StatusCode::OK, "{p}");
    assert_eq!(p["status"], "AKTIF");
    assert_eq!(p["dibuat_oleh_nama"], "Rani Kusuma");
    let pid = p["id"].as_i64().unwrap();

    // Pengajuan dengan perintah tertaut eksplisit -> diterima.
    let (s, l2) = req(&app, Method::POST, "/api/lembur", Some(&admin), Some(json!({
        "karyawan_id": kid, "tanggal": "2026-12-08", "jam_mulai": "17:00", "jam_selesai": "20:00",
        "jenis": "HARI_KERJA", "alasan": "Sesuai SPL", "perintah_id": pid }))).await;
    assert_eq!(s, StatusCode::OK, "{l2}");
    assert_eq!(l2["perintah_id"], pid);
    let lid2 = l2["id"].as_i64().unwrap();

    // Perintah untuk tanggal lain tidak cocok -> 400.
    let (s, p2) = req(&app, Method::POST, "/api/perintah-lembur", Some(&admin), Some(json!({
        "karyawan_id": kid, "tanggal": "2026-12-09", "jam_mulai": "17:00", "jam_selesai": "19:00",
        "tugas": "Lembur lain" }))).await;
    assert_eq!(s, StatusCode::OK, "{p2}");
    let pid2 = p2["id"].as_i64().unwrap();
    let (s, v) = req(&app, Method::POST, "/api/lembur", Some(&admin), Some(json!({
        "karyawan_id": kid, "tanggal": "2026-12-08", "jam_mulai": "17:00", "jam_selesai": "18:00",
        "jenis": "HARI_KERJA", "alasan": "Salah taut", "perintah_id": pid2 }))).await;
    assert_eq!(s, StatusCode::BAD_REQUEST, "{v}");

    // Batalkan perintah kedua; perintah yang sudah dibatalkan tidak
    // dapat dipakai lagi.
    let (s, v) = req(&app, Method::PUT, &format!("/api/perintah-lembur/{pid2}/status"), Some(&admin), Some(json!({ "status": "Dibatalkan" }))).await;
    assert_eq!(s, StatusCode::OK, "{v}");
    assert_eq!(v["status"], "DIBATALKAN");
    let (s, v) = req(&app, Method::POST, "/api/lembur", Some(&admin), Some(json!({
        "karyawan_id": kid, "tanggal": "2026-12-09", "jam_mulai": "17:00", "jam_selesai": "19:00",
        "jenis": "HARI_KERJA", "alasan": "SPL batal", "perintah_id": pid2 }))).await;
    assert_eq!(s, StatusCode::BAD_REQUEST, "{v}");

    // Setujui pengajuan tertaut sampai final -> perintah TERPAKAI.
    let (s, v) = req(&app, Method::PUT, &format!("/api/lembur/{lid2}/status"), Some(&admin), Some(json!({ "status": "Disetujui" }))).await;
    assert_eq!(s, StatusCode::OK, "{v}");
    assert_eq!(v["status"], "Disetujui");
    let (s, v) = req(&app, Method::GET, &format!("/api/perintah-lembur?karyawan_id={kid}&status=TERPAKAI"), Some(&admin), None).await;
    assert_eq!(s, StatusCode::OK, "{v}");
    assert!(v.as_array().unwrap().iter().any(|r| r["id"].as_i64() == Some(pid)), "{v}");

    // Perintah contoh seed untuk Dewi (tertulis atas nama manajer)
    // tampil di daftar dan dapat ditautkan otomatis tanpa id.
    let (s, v) = req(&app, Method::GET, "/api/perintah-lembur?karyawan_id=3&status=AKTIF", Some(&manajer), None).await;
    assert_eq!(s, StatusCode::OK, "{v}");
    let contoh = v.as_array().unwrap().first().expect("perintah contoh Dewi ada").clone();
    assert_eq!(contoh["dibuat_oleh_nama"], "Budi Santoso");
    let tgl_contoh = contoh["tanggal"].as_str().unwrap().to_string();
    let (s, l3) = req(&app, Method::POST, "/api/lembur", Some(&kary), Some(json!({
        "karyawan_id": 3, "tanggal": tgl_contoh, "jam_mulai": "17:00", "jam_selesai": "19:00",
        "jenis": "HARI_KERJA", "alasan": "Menjalankan SPL contoh" }))).await;
    assert_eq!(s, StatusCode::OK, "{l3}");
    assert_eq!(l3["perintah_id"], contoh["id"]);
}

#[tokio::test]
async fn aturan_lembur_realisasi_minimum_pembulatan() {
    let app = test_app("realisasi").await;
    let admin = token(&app, "admin@karsa.id", "admin123").await;
    // Pokok 8.650.000 tanpa tunjangan tetap -> upah sejam 50.000.
    let k = buat_karyawan(&app, &admin, "Realisasi Orang", "realisasi.orang@karsa.id", 8_650_000, json!({})).await;
    let kid = k["id"].as_i64().unwrap();
    // Akun Karyawan tertaut agar pemilik dapat mengisi realisasi.
    let (s, v) = req(&app, Method::POST, "/api/pengguna", Some(&admin), Some(json!({
        "nama": "Realisasi Orang", "email": "realisasi.orang@karsa.id", "password": "realisasi123",
        "peran": "Karyawan", "karyawan_id": kid }))).await;
    assert_eq!(s, StatusCode::OK, "{v}");
    let pemilik = token(&app, "realisasi.orang@karsa.id", "realisasi123").await;

    // Rencana 3 jam -> 275.000 (jangkar dokumen).
    let (s, l) = req(&app, Method::POST, "/api/lembur", Some(&admin), Some(json!({
        "karyawan_id": kid, "tanggal": "2026-12-07", "jam_mulai": "17:00", "jam_selesai": "20:00",
        "jenis": "HARI_KERJA", "alasan": "Rencana 3 jam" }))).await;
    assert_eq!(s, StatusCode::OK, "{l}");
    assert_eq!(l["total_upah"], 275_000);
    let lid = l["id"].as_i64().unwrap();

    // Orang lain (akun karyawan seed, bukan pemilik/atasan) -> 403.
    let asing = token(&app, "karyawan@karsa.id", "karyawan123").await;
    let (s, v) = req(&app, Method::PUT, &format!("/api/lembur/{lid}/realisasi"), Some(&asing), Some(json!({
        "realisasi_mulai": "17:00", "realisasi_selesai": "19:00" }))).await;
    assert_eq!(s, StatusCode::FORBIDDEN, "{v}");

    // Pemilik mengisi realisasi 2 jam -> dibayar 2 jam:
    // 1 x 1,5 + 1 x 2 = 3,5 x 50.000 = 175.000.
    let (s, v) = req(&app, Method::PUT, &format!("/api/lembur/{lid}/realisasi"), Some(&pemilik), Some(json!({
        "realisasi_mulai": "17:00", "realisasi_selesai": "19:00" }))).await;
    assert_eq!(s, StatusCode::OK, "{v}");
    assert_eq!(v["durasi_rencana_menit"], 180);
    assert_eq!(v["durasi_realisasi_menit"], 120);
    assert_eq!(v["durasi_dibayar_menit"], 120);
    assert_eq!(v["total_jam"], 2.0);
    assert_eq!(v["total_upah"], 175_000);

    // Persetujuan final mempertahankan hitungan realisasi.
    let (s, v) = req(&app, Method::PUT, &format!("/api/lembur/{lid}/status"), Some(&admin), Some(json!({ "status": "Disetujui" }))).await;
    assert_eq!(s, StatusCode::OK, "{v}");
    assert_eq!(v["status"], "Disetujui");
    assert_eq!(v["total_upah"], 175_000);

    // Realisasi TIDAK dapat diubah setelah status akhir.
    let (s, _) = req(&app, Method::PUT, &format!("/api/lembur/{lid}/realisasi"), Some(&pemilik), Some(json!({
        "realisasi_mulai": "17:00", "realisasi_selesai": "18:00" }))).await;
    assert_eq!(s, StatusCode::BAD_REQUEST);

    // Realisasi 4 jam dari rencana 3 jam -> dibayar 3 jam (275.000).
    let (s, l2) = req(&app, Method::POST, "/api/lembur", Some(&admin), Some(json!({
        "karyawan_id": kid, "tanggal": "2026-12-08", "jam_mulai": "17:00", "jam_selesai": "20:00",
        "jenis": "HARI_KERJA", "alasan": "Rencana 3 realisasi 4",
        "realisasi_mulai": "17:00", "realisasi_selesai": "21:00" }))).await;
    assert_eq!(s, StatusCode::OK, "{l2}");
    assert_eq!(l2["durasi_realisasi_menit"], 240);
    assert_eq!(l2["durasi_dibayar_menit"], 180);
    assert_eq!(l2["total_upah"], 275_000);

    // Pembulatan 30: durasi 74 menit -> dibayar 60 menit (75.000).
    set_parameter(&app, &admin, "lembur.pembulatan_menit", "30").await;
    let (s, l3) = req(&app, Method::POST, "/api/lembur", Some(&admin), Some(json!({
        "karyawan_id": kid, "tanggal": "2026-12-09", "jam_mulai": "17:00", "jam_selesai": "18:14",
        "jenis": "HARI_KERJA", "alasan": "Uji pembulatan" }))).await;
    assert_eq!(s, StatusCode::OK, "{l3}");
    assert_eq!(l3["durasi_rencana_menit"], 74);
    assert_eq!(l3["durasi_dibayar_menit"], 60);
    assert_eq!(l3["total_upah"], 75_000);

    // Minimum 30: durasi 20 menit -> dibayar 0, upah 0.
    set_parameter(&app, &admin, "lembur.minimum_menit", "30").await;
    let (s, l4) = req(&app, Method::POST, "/api/lembur", Some(&admin), Some(json!({
        "karyawan_id": kid, "tanggal": "2026-12-10", "jam_mulai": "17:00", "jam_selesai": "17:20",
        "jenis": "HARI_KERJA", "alasan": "Di bawah minimum" }))).await;
    assert_eq!(s, StatusCode::OK, "{l4}");
    assert_eq!(l4["durasi_dibayar_menit"], 0);
    assert_eq!(l4["total_upah"], 0);
}

#[tokio::test]
async fn aturan_lembur_batas_jam_libur_dan_pengajuan() {
    let app = test_app("batas_lembur").await;
    let admin = token(&app, "admin@karsa.id", "admin123").await;
    let k = buat_karyawan(&app, &admin, "Batas Orang", "batas.orang@karsa.id", 8_650_000, json!({})).await;
    let kid = k["id"].as_i64().unwrap();
    async fn ajukan(app: &Router, admin: &str, kid: i64, tanggal: &str, mulai: &str, selesai: &str, jenis: &str) -> (StatusCode, Value) {
        req(app, Method::POST, "/api/lembur", Some(admin), Some(json!({
            "karyawan_id": kid, "tanggal": tanggal, "jam_mulai": mulai, "jam_selesai": selesai,
            "jenis": jenis, "alasan": "Uji batas" }))).await
    }

    // Batas harian 4 jam: 3 jam diterima, tambahan 2 jam -> 400.
    let (s, _) = ajukan(&app, &admin, kid, "2026-12-07", "17:00", "20:00", "HARI_KERJA").await;
    assert_eq!(s, StatusCode::OK);
    let (s, v) = ajukan(&app, &admin, kid, "2026-12-07", "20:00", "22:00", "HARI_KERJA").await;
    assert_eq!(s, StatusCode::BAD_REQUEST, "{v}");
    assert!(v["error"]["message"].as_str().unwrap().contains("batas per hari"), "{v}");

    // Batas mingguan 18 jam: Sel-Kam masing-masing 4 jam lolos
    // (kumulatif 3+4+4+4 = 15), Jumat 4 jam -> 19 > 18 -> 400.
    for tgl in ["2026-12-08", "2026-12-09", "2026-12-10"] {
        let (s, v) = ajukan(&app, &admin, kid, tgl, "17:00", "21:00", "HARI_KERJA").await;
        assert_eq!(s, StatusCode::OK, "{tgl}: {v}");
    }
    let (s, v) = ajukan(&app, &admin, kid, "2026-12-11", "17:00", "21:00", "HARI_KERJA").await;
    assert_eq!(s, StatusCode::BAD_REQUEST, "{v}");
    assert!(v["error"]["message"].as_str().unwrap().contains("batas per minggu"), "{v}");

    // Lembur HARI_LIBUR 9 jam TIDAK kena batas Pasal 26 (pola
    // Kepmenaker): tetap diterima seperti perilaku lama.
    let (s, v) = ajukan(&app, &admin, kid, "2026-12-13", "08:00", "17:00", "HARI_LIBUR").await;
    assert_eq!(s, StatusCode::OK, "{v}");
    assert_eq!(v["total_upah"], 950_000);

    // Flag libur: cuti bersama Natal 2026-12-24 adalah contoh seed
    // dengan lembur_berlaku = false -> pengajuan ditolak.
    let (s, libur) = req(&app, Method::GET, "/api/kalender/libur?tahun=2026", Some(&admin), None).await;
    assert_eq!(s, StatusCode::OK);
    let natal = libur.as_array().unwrap().iter().find(|h| h["tanggal"] == "2026-12-24").expect("libur 24 Des ada").clone();
    assert_eq!(natal["lembur_berlaku"], false, "{natal}");
    let libur_id = natal["id"].as_i64().unwrap();
    let (s, v) = ajukan(&app, &admin, kid, "2026-12-24", "08:00", "10:00", "HARI_LIBUR").await;
    assert_eq!(s, StatusCode::BAD_REQUEST, "{v}");
    assert!(v["error"]["message"].as_str().unwrap().contains("bukan hari lembur"), "{v}");
    // Admin HR mengubah flag-nya -> pengajuan diterima.
    let (s, v) = req(&app, Method::PUT, &format!("/api/kalender/libur/{libur_id}/lembur-berlaku"), Some(&admin), Some(json!({ "lembur_berlaku": true }))).await;
    assert_eq!(s, StatusCode::OK, "{v}");
    assert_eq!(v["lembur_berlaku"], true);
    let (s, v) = ajukan(&app, &admin, kid, "2026-12-24", "08:00", "10:00", "HARI_LIBUR").await;
    assert_eq!(s, StatusCode::OK, "{v}");

    // Batas hari pengajuan 3: tanggal 5 hari lalu -> 400; hari ini OK.
    set_parameter(&app, &admin, "lembur.batas_hari_pengajuan", "3").await;
    let k2 = buat_karyawan(&app, &admin, "Surut Orang", "surut.orang@karsa.id", 8_650_000, json!({})).await;
    let kid2 = k2["id"].as_i64().unwrap();
    let hari_ini = chrono::Local::now().date_naive();
    let lima_lalu = (hari_ini - chrono::Duration::days(5)).format("%Y-%m-%d").to_string();
    let (s, v) = req(&app, Method::POST, "/api/lembur", Some(&admin), Some(json!({
        "karyawan_id": kid2, "tanggal": lima_lalu, "jam_mulai": "17:00", "jam_selesai": "18:00",
        "jenis": "HARI_KERJA", "alasan": "Terlambat mengajukan" }))).await;
    assert_eq!(s, StatusCode::BAD_REQUEST, "{v}");
    assert!(v["error"]["message"].as_str().unwrap().contains("batas hari pengajuan"), "{v}");
    let (s, v) = req(&app, Method::POST, "/api/lembur", Some(&admin), Some(json!({
        "karyawan_id": kid2, "tanggal": hari_ini.format("%Y-%m-%d").to_string(), "jam_mulai": "17:00", "jam_selesai": "18:00",
        "jenis": "HARI_KERJA", "alasan": "Hari ini" }))).await;
    assert_eq!(s, StatusCode::OK, "{v}");
}

#[tokio::test]
async fn rekap_absensi_periode_telat_dan_alpa() {
    let (app, url) = test_app_url("rekapabs").await;
    let admin = token(&app, "admin@karsa.id", "admin123").await;
    let k = buat_karyawan(&app, &admin, "Rekap Orang", "rekap.orang@karsa.id", 6_000_000, json!({})).await;
    let kid = k["id"].as_i64().unwrap() as i32;

    // Tanam data uji: 2x telat (15 & 45 menit dari jadwal 08:00,
    // toleransi snapshot 0), 2x alpa, 1x hadir, 1x izin.
    let db = karsa_sdm_backend::db::connect(&url).await.expect("koneksi kedua untuk tanam data");
    let repo = karsa_sdm_backend::repositories::AbsensiRepository::new(db);
    let jadwal = Some(("Tetap (Senin-Jumat)", "08:00", "17:00"));
    repo.create_berjadwal_tol(kid, "2026-12-01", Some("08:15".to_string()), Some("17:00".to_string()), "Terlambat", 0.0, "Rekap Orang", "Operasional", jadwal, Some(0), None).await.unwrap();
    repo.create_berjadwal_tol(kid, "2026-12-02", Some("08:45".to_string()), Some("17:00".to_string()), "Terlambat", 0.0, "Rekap Orang", "Operasional", jadwal, Some(0), None).await.unwrap();
    repo.create_berjadwal_tol(kid, "2026-12-03", None, None, "Alpa", 0.0, "Rekap Orang", "Operasional", jadwal, Some(0), None).await.unwrap();
    repo.create_berjadwal_tol(kid, "2026-12-04", None, None, "Alpa", 0.0, "Rekap Orang", "Operasional", jadwal, Some(0), None).await.unwrap();
    repo.create_berjadwal_tol(kid, "2026-12-05", Some("07:55".to_string()), Some("17:00".to_string()), "Hadir", 0.0, "Rekap Orang", "Operasional", jadwal, Some(0), None).await.unwrap();
    repo.create_berjadwal_tol(kid, "2026-12-06", None, None, "Izin", 0.0, "Rekap Orang", "Operasional", jadwal, Some(0), None).await.unwrap();

    // Rekap Admin: baris karyawan uji memuat angka persis.
    let (s, v) = req(&app, Method::GET, "/api/absensi/rekap-periode?dari=2026-12-01&sampai=2026-12-31", Some(&admin), None).await;
    assert_eq!(s, StatusCode::OK, "{v}");
    let baris = v.as_array().unwrap().iter().find(|r| r["karyawan_id"].as_i64() == Some(kid as i64)).expect("baris rekap karyawan uji ada").clone();
    assert_eq!(baris["nama"], "Rekap Orang");
    assert_eq!(baris["jumlah_terlambat"], 2);
    assert_eq!(baris["total_menit_terlambat"], 60);
    let rincian = baris["terlambat_rincian"].as_array().unwrap();
    assert_eq!(rincian.len(), 2);
    assert_eq!(rincian[0]["tanggal"], "2026-12-01");
    assert_eq!(rincian[0]["menit"], 15);
    assert_eq!(rincian[1]["tanggal"], "2026-12-02");
    assert_eq!(rincian[1]["menit"], 45);
    assert_eq!(baris["jumlah_alpa"], 2);
    assert_eq!(baris["tanggal_alpa"], json!(["2026-12-03", "2026-12-04"]));
    assert_eq!(baris["jumlah_hadir"], 1);
    assert_eq!(baris["jumlah_izin"], 1);
    assert_eq!(baris["jumlah_hari_tercatat"], 6);

    // Urutan: total menit terlambat terbesar dulu.
    let totals: Vec<i64> = v.as_array().unwrap().iter().map(|r| r["total_menit_terlambat"].as_i64().unwrap()).collect();
    let mut urut = totals.clone(); urut.sort_by(|a, b| b.cmp(a));
    assert_eq!(totals, urut);

    // Ekspor CSV memuat baris & angka yang sama.
    let (s, csv) = req_teks(&app, "/api/absensi/rekap-periode/ekspor?dari=2026-12-01&sampai=2026-12-31", Some(&admin)).await;
    assert_eq!(s, StatusCode::OK);
    assert!(csv.starts_with("karyawan_id,nama,divisi,"), "{csv}");
    assert!(csv.contains("Rekap Orang"), "{csv}");
    assert!(csv.contains("2026-12-01 (15 menit)"), "{csv}");
    assert!(csv.contains("2026-12-03; 2026-12-04"), "{csv}");

    // Peran Karyawan: hanya baris miliknya sendiri (Dewi, id 3).
    let kary = token(&app, "karyawan@karsa.id", "karyawan123").await;
    let (s, v) = req(&app, Method::GET, "/api/absensi/rekap-periode?dari=2026-12-01&sampai=2026-12-31", Some(&kary), None).await;
    assert_eq!(s, StatusCode::OK, "{v}");
    let rows = v.as_array().unwrap();
    assert!(!rows.is_empty(), "Dewi punya baris absensi seed pada periode ini");
    assert!(rows.iter().all(|r| r["karyawan_id"].as_i64() == Some(3)), "{v}");

    // Validasi rentang: terbalik, terlalu panjang, tanpa parameter.
    let (s, v) = req(&app, Method::GET, "/api/absensi/rekap-periode?dari=2026-12-31&sampai=2026-12-01", Some(&admin), None).await;
    assert_eq!(s, StatusCode::BAD_REQUEST, "{v}");
    assert_format_error(&v);
    let (s, _) = req(&app, Method::GET, "/api/absensi/rekap-periode?dari=2025-01-01&sampai=2026-12-31", Some(&admin), None).await;
    assert_eq!(s, StatusCode::BAD_REQUEST);
    let (s, _) = req(&app, Method::GET, "/api/absensi/rekap-periode", Some(&admin), None).await;
    assert_eq!(s, StatusCode::BAD_REQUEST);

    // Rekap mingguan lama tidak berubah perilakunya.
    let (s, v) = req(&app, Method::GET, "/api/absensi/rekap", Some(&admin), None).await;
    assert_eq!(s, StatusCode::OK, "{v}");
    assert_eq!(v.as_array().unwrap().len(), 5);
}

// ============================================================
// AUDIT OPERASIONAL 2026-12-10: guard peran payroll & data master,
// klaim yang disetujui terlambat, dan generate ulang yang aman.
// ============================================================

#[tokio::test]
async fn audit_peran_payroll_dan_master_terjaga() {
    let app = test_app("audit_peran").await;
    let admin = token(&app, "admin@karsa.id", "admin123").await;
    let manajer = token(&app, "manajer@karsa.id", "manajer123").await;
    let kary = token(&app, "karyawan@karsa.id", "karyawan123").await;
    // Akun karyawan@karsa.id tertaut karyawan id 3 (seed).
    // Generate & status payroll: hanya Admin HR.
    let (s, e) = req(&app, Method::POST, "/api/payroll/generate", Some(&kary), Some(json!({ "periode": "2031-01" }))).await;
    assert_eq!(s, StatusCode::FORBIDDEN, "{e}");
    assert_format_error(&e);
    let (s, e) = req(&app, Method::POST, "/api/payroll/generate", Some(&manajer), Some(json!({ "periode": "2031-01" }))).await;
    assert_eq!(s, StatusCode::FORBIDDEN, "{e}");
    let (s, _) = req(&app, Method::POST, "/api/payroll/generate", Some(&admin), Some(json!({ "periode": "2031-01" }))).await;
    assert_eq!(s, StatusCode::OK);
    let (s, slips) = req(&app, Method::GET, "/api/payroll?periode=2031-01", Some(&admin), None).await;
    assert_eq!(s, StatusCode::OK);
    let slip_id = slips.as_array().unwrap()[0]["id"].as_i64().unwrap();
    let (s, e) = req(&app, Method::PUT, &format!("/api/payroll/{slip_id}/status"), Some(&kary), Some(json!({ "status": "Terbayar" }))).await;
    assert_eq!(s, StatusCode::FORBIDDEN, "{e}");
    let (s, e) = req(&app, Method::PUT, &format!("/api/payroll/{slip_id}/status"), Some(&manajer), Some(json!({ "status": "Terbayar" }))).await;
    assert_eq!(s, StatusCode::FORBIDDEN, "{e}");
    // Ekspor payroll: Admin HR / Manajer boleh, Karyawan tidak.
    let (s, _) = req(&app, Method::GET, "/api/payroll/ekspor?periode=2031-01", Some(&kary), None).await;
    assert_eq!(s, StatusCode::FORBIDDEN);
    let (s, _) = req(&app, Method::GET, "/api/payroll/ekspor?periode=2031-01", Some(&manajer), None).await;
    assert_eq!(s, StatusCode::OK);
    // Data master karyawan: buat hanya Admin HR.
    let (s, e) = req(&app, Method::POST, "/api/karyawan", Some(&kary), Some(json!({
        "nama": "Penyusup Master", "email": "penyusup.master@karsa.id", "telepon": "0812",
        "divisi": "Operasional", "jabatan": "Staff", "status": "Aktif",
        "tanggal_masuk": "2024-01-02", "gaji_pokok": 5000000 }))).await;
    assert_eq!(s, StatusCode::FORBIDDEN, "{e}");
    // Daftar karyawan untuk peran Karyawan: hanya dirinya sendiri.
    let (s, daftar) = req(&app, Method::GET, "/api/karyawan", Some(&kary), None).await;
    assert_eq!(s, StatusCode::OK);
    let daftar = daftar.as_array().unwrap();
    assert_eq!(daftar.len(), 1, "daftar karyawan peran Karyawan hanya berisi dirinya: {daftar:?}");
    assert_eq!(daftar[0]["id"], 3);
    // Detail karyawan lain: 403; milik sendiri: 200.
    let (s, _) = req(&app, Method::GET, "/api/karyawan/1", Some(&kary), None).await;
    assert_eq!(s, StatusCode::FORBIDDEN);
    let (s, _) = req(&app, Method::GET, "/api/karyawan/3", Some(&kary), None).await;
    assert_eq!(s, StatusCode::OK);
    // Rekap pajak tahunan: Karyawan 403, Manajer 200.
    let (s, _) = req(&app, Method::GET, "/api/rekap-pajak?tahun=2031", Some(&kary), None).await;
    assert_eq!(s, StatusCode::FORBIDDEN);
    let (s, _) = req(&app, Method::GET, "/api/rekap-pajak?tahun=2031", Some(&manajer), None).await;
    assert_eq!(s, StatusCode::OK);
    // Kinerja: buat oleh Karyawan 403; daftar Karyawan hanya miliknya.
    let (s, e) = req(&app, Method::POST, "/api/kinerja", Some(&kary), Some(json!({
        "karyawan_id": 3, "periode": "2031-01", "skor": 90, "catatan": "uji" }))).await;
    assert_eq!(s, StatusCode::FORBIDDEN, "{e}");
    let (s, _) = req(&app, Method::POST, "/api/kinerja", Some(&admin), Some(json!({
        "karyawan_id": 1, "periode": "2031-01", "skor": 88, "catatan": "untuk karyawan 1" }))).await;
    assert_eq!(s, StatusCode::OK);
    let (s, daftar) = req(&app, Method::GET, "/api/kinerja", Some(&kary), None).await;
    assert_eq!(s, StatusCode::OK);
    assert!(daftar.as_array().unwrap().iter().all(|k| k["karyawan_id"].as_i64() == Some(3)), "{daftar}");
    // Kontrak: buat oleh Karyawan 403; daftar Karyawan hanya miliknya.
    let (s, e) = req(&app, Method::POST, "/api/kontrak", Some(&kary), Some(json!({
        "karyawan_id": 3, "jenis": "PKWT", "nomor_kontrak": "PKWT/UJI/001", "tanggal_mulai": "2031-01-01", "tanggal_selesai": "2031-12-31",
        "catatan": "uji" }))).await;
    assert_eq!(s, StatusCode::FORBIDDEN, "{e}");
    let (s, daftar) = req(&app, Method::GET, "/api/kontrak", Some(&kary), None).await;
    assert_eq!(s, StatusCode::OK);
    assert!(daftar.as_array().unwrap().iter().all(|k| k["karyawan_id"].as_i64() == Some(3)), "{daftar}");
    // Rekrutmen: buat lowongan oleh Karyawan 403.
    let (s, e) = req(&app, Method::POST, "/api/lowongan", Some(&kary), Some(json!({
        "posisi": "Penyusup", "divisi": "Operasional", "penempatan": "Jambi", "status": "Aktif" }))).await;
    assert_eq!(s, StatusCode::FORBIDDEN, "{e}");
}

#[tokio::test]
async fn audit_klaim_telat_masuk_generate_ulang_dan_terbayar_final() {
    let app = test_app("audit_klaim_telat").await;
    let admin = token(&app, "admin@karsa.id", "admin123").await;
    let k = buat_karyawan(&app, &admin, "Uji Klaim Telat", "uji.klaim.telat@karsa.id", 8_000_000, json!({})).await;
    let kid = k["id"].as_i64().unwrap();
    let (s, kategori) = req(&app, Method::GET, "/api/kategori-klaim", Some(&admin), None).await;
    assert_eq!(s, StatusCode::OK);
    let kat = kategori.as_array().unwrap().iter().find(|c| c["nama"] == "Transportasi").unwrap().clone();
    // Klaim dibuat untuk periode 2032-05 TETAPI payroll periode itu
    // digenerate SEBELUM klaim disetujui.
    let (s, klaim) = req(&app, Method::POST, "/api/klaim", Some(&admin), Some(json!({
        "karyawan_id": kid, "kategori_id": kat["id"], "tanggal": "2032-05-10", "nominal": 150000, "keterangan": "klaim telat"
    }))).await;
    assert_eq!(s, StatusCode::OK, "{klaim}");
    let klaim_id = klaim["id"].as_i64().unwrap();
    let (s, _) = req(&app, Method::POST, "/api/payroll/generate", Some(&admin), Some(json!({ "periode": "2032-05" }))).await;
    assert_eq!(s, StatusCode::OK);
    let ambil_slip = |slips: &Value| slips.as_array().unwrap().iter().find(|p| p["karyawan_id"].as_i64() == Some(kid)).unwrap().clone();
    let (s, slips) = req(&app, Method::GET, "/api/payroll?periode=2032-05", Some(&admin), None).await;
    assert_eq!(s, StatusCode::OK);
    let slip = ambil_slip(&slips);
    assert!(!slip["detail"].as_array().unwrap().iter().any(|d| d["nama"] == "Klaim Transportasi"), "klaim belum disetujui tidak boleh masuk: {slip}");
    let bersih_awal = slip["gaji_bersih"].as_i64().unwrap();
    // Klaim disetujui SETELAH generate → generate ulang WAJIB
    // memasukkannya (perilaku lama: hilang selamanya).
    let (s, klaim) = req(&app, Method::PUT, &format!("/api/klaim/{klaim_id}/status"), Some(&admin), Some(json!({ "status": "Disetujui" }))).await;
    assert_eq!(s, StatusCode::OK, "{klaim}");
    let (s, _) = req(&app, Method::POST, "/api/payroll/generate", Some(&admin), Some(json!({ "periode": "2032-05" }))).await;
    assert_eq!(s, StatusCode::OK);
    let (s, slips) = req(&app, Method::GET, "/api/payroll?periode=2032-05", Some(&admin), None).await;
    assert_eq!(s, StatusCode::OK);
    let slip = ambil_slip(&slips);
    assert!(slip["detail"].as_array().unwrap().iter().any(|d| d["nama"] == "Klaim Transportasi" && d["jumlah"].as_i64() == Some(150_000)), "klaim telat harus masuk setelah generate ulang: {slip}");
    assert_eq!(slip["gaji_bersih"].as_i64().unwrap(), bersih_awal + 150_000, "{slip}");
    let (s, daftar) = req(&app, Method::GET, &format!("/api/klaim?karyawan_id={kid}"), Some(&admin), None).await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(daftar[0]["masuk_payroll"], true);
    // Baris ditandai Terbayar → final: klaim kedua yang disetujui
    // sesudahnya TIDAK mengubah baris Terbayar pada generate ulang.
    let slip_id = slip["id"].as_i64().unwrap();
    let (s, _) = req(&app, Method::PUT, &format!("/api/payroll/{slip_id}/status"), Some(&admin), Some(json!({ "status": "Terbayar" }))).await;
    assert_eq!(s, StatusCode::OK);
    let (s, klaim2) = req(&app, Method::POST, "/api/klaim", Some(&admin), Some(json!({
        "karyawan_id": kid, "kategori_id": kat["id"], "tanggal": "2032-05-20", "nominal": 99000, "keterangan": "klaim kedua"
    }))).await;
    assert_eq!(s, StatusCode::OK, "{klaim2}");
    let klaim2_id = klaim2["id"].as_i64().unwrap();
    let (s, _) = req(&app, Method::PUT, &format!("/api/klaim/{klaim2_id}/status"), Some(&admin), Some(json!({ "status": "Disetujui" }))).await;
    assert_eq!(s, StatusCode::OK);
    let (s, _) = req(&app, Method::POST, "/api/payroll/generate", Some(&admin), Some(json!({ "periode": "2032-05" }))).await;
    assert_eq!(s, StatusCode::OK);
    let (s, slips) = req(&app, Method::GET, "/api/payroll?periode=2032-05", Some(&admin), None).await;
    assert_eq!(s, StatusCode::OK);
    let slip = ambil_slip(&slips);
    assert_eq!(slip["status"], "Terbayar");
    assert_eq!(slip["gaji_bersih"].as_i64().unwrap(), bersih_awal + 150_000, "baris Terbayar tidak berubah: {slip}");
    assert_eq!(slip["detail"].as_array().unwrap().iter().filter(|d| d["nama"] == "Klaim Transportasi").count(), 1);
}

#[tokio::test]
async fn audit_kasbon_generate_ulang_bulan_awal_tidak_ganda() {
    let app = test_app("audit_kasbon_ulang").await;
    let admin = token(&app, "admin@karsa.id", "admin123").await;
    let k = buat_karyawan(&app, &admin, "Uji Kasbon Ulang", "uji.kasbon.ulang@karsa.id", 8_000_000, json!({})).await;
    let kid = k["id"].as_i64().unwrap();
    let (s, kb) = req(&app, Method::POST, "/api/kasbon", Some(&admin), Some(json!({
        "karyawan_id": kid, "tanggal": "2033-01-05", "nominal": 1000000, "cicilan_per_bulan": 400000, "keterangan": "uji ulang"
    }))).await;
    assert_eq!(s, StatusCode::OK, "{kb}");
    let kb_id = kb["id"].as_i64().unwrap();
    let cek_kasbon = |daftar: &Value| daftar.as_array().unwrap().iter().find(|x| x["id"].as_i64() == Some(kb_id)).unwrap().clone();
    // Generate dua bulan, lalu generate ULANG bulan pertama:
    // pembayaran bulan pertama diganti, bukan ditambah.
    for periode in ["2033-02", "2033-03"] {
        let (s, _) = req(&app, Method::POST, "/api/payroll/generate", Some(&admin), Some(json!({ "periode": periode }))).await;
        assert_eq!(s, StatusCode::OK);
    }
    let (s, _) = req(&app, Method::POST, "/api/payroll/generate", Some(&admin), Some(json!({ "periode": "2033-02" }))).await;
    assert_eq!(s, StatusCode::OK);
    let (s, daftar) = req(&app, Method::GET, &format!("/api/kasbon?karyawan_id={kid}"), Some(&admin), None).await;
    assert_eq!(s, StatusCode::OK);
    let baris = cek_kasbon(&daftar);
    assert_eq!(baris["total_terbayar"], 800_000, "generate ulang bulan awal tidak menggandakan: {baris}");
    assert_eq!(baris["sisa"], 200_000);
    assert_eq!(baris["status"], "AKTIF");
    // Bulan terakhir melunasi tepat; generate ulang bulan itu pun
    // tetap LUNAS dengan total yang sama.
    let (s, _) = req(&app, Method::POST, "/api/payroll/generate", Some(&admin), Some(json!({ "periode": "2033-04" }))).await;
    assert_eq!(s, StatusCode::OK);
    let (s, _) = req(&app, Method::POST, "/api/payroll/generate", Some(&admin), Some(json!({ "periode": "2033-04" }))).await;
    assert_eq!(s, StatusCode::OK);
    let (s, daftar) = req(&app, Method::GET, &format!("/api/kasbon?karyawan_id={kid}"), Some(&admin), None).await;
    assert_eq!(s, StatusCode::OK);
    let baris = cek_kasbon(&daftar);
    assert_eq!(baris["total_terbayar"], 1_000_000, "{baris}");
    assert_eq!(baris["sisa"], 0);
    assert_eq!(baris["status"], "LUNAS");
    // Slip bulan pertama tetap memuat tepat satu baris potongan 400rb.
    let (s, slips) = req(&app, Method::GET, "/api/payroll?periode=2033-02", Some(&admin), None).await;
    assert_eq!(s, StatusCode::OK);
    let slip = slips.as_array().unwrap().iter().find(|p| p["karyawan_id"].as_i64() == Some(kid)).unwrap();
    let potongan: Vec<_> = slip["detail"].as_array().unwrap().iter().filter(|d| d["nama"] == "Potongan Kasbon").collect();
    assert_eq!(potongan.len(), 1, "{slip}");
    assert_eq!(potongan[0]["jumlah"].as_i64(), Some(400_000));
}
