pub mod auth;
pub mod db;
pub mod entities;
pub mod error;
pub mod handlers;
pub mod models;
pub mod repositories;
pub mod services;

use axum::{extract::DefaultBodyLimit, routing::{get, post, put}, Router};
use sea_orm::DatabaseConnection;
use tower_http::cors::{Any, CorsLayer};

#[derive(Clone)]
pub struct AppState {
    pub db: DatabaseConnection,
    pub jwt_secret: String,
    /// Folder penyimpanan berkas dokumen terunggah (migrasi 005):
    /// dari env UPLOAD_DIR, bawaan "uploads" relatif ke proses.
    pub upload_dir: String,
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
        // Rekap absensi periode (migrasi 024): telat (total menit +
        // rincian) & tidak hadir per karyawan; rute statis sebelum
        // /absensi/:id/foto/:jenis.
        .route("/absensi/rekap-periode", get(handlers::absensi::rekap_periode))
        .route("/absensi/rekap-periode/ekspor", get(handlers::absensi::rekap_periode_ekspor))
        // Absensi ONLINE foto + GPS (migrasi 023): self-service
        // khusus akun Karyawan untuk dirinya sendiri (multipart;
        // DefaultBodyLimit dimatikan seperti route unggahan lain —
        // batas 5 MB ditegakkan handler saat streaming).
        .route("/absensi/masuk-online", post(handlers::absensi::masuk_online).layer(DefaultBodyLimit::disable()))
        .route("/absensi/keluar-online", post(handlers::absensi::keluar_online).layer(DefaultBodyLimit::disable()))
        .route("/absensi/:id/foto/:jenis", get(handlers::absensi::foto))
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
        // Perjalanan dinas (migrasi 006). TIDAK ADA DELETE perjalanan:
        // DELETE /perjalanan/:id menjawab 405 format tunggal —
        // pengajuan yang salah diarahkan ke status Ditolak.
        .route("/perjalanan", get(handlers::perjalanan::list).post(handlers::perjalanan::create))
        // PENTING: /perjalanan/ekspor SEBELUM /perjalanan/:id agar tidak bentrok.
        .route("/perjalanan/ekspor", get(handlers::perjalanan::export))
        .route("/perjalanan/:id", get(handlers::perjalanan::get_one)
            .delete(handlers::perjalanan::hapus_tidak_didukung))
        .route("/perjalanan/:id/status", put(handlers::perjalanan::update_status))
        .route("/payroll", get(handlers::payroll::list))
        .route("/payroll/generate", post(handlers::payroll::generate))
        // Ekspor CSV payroll (register / PPh 21 / iuran BPJS) —
        // rute statis SEBELUM /payroll/:id.
        .route("/payroll/ekspor", get(handlers::payroll::export_register))
        .route("/payroll/ekspor-pph", get(handlers::payroll::export_pph))
        .route("/payroll/ekspor-bpjs", get(handlers::payroll::export_bpjs))
        .route("/payroll/:id", get(handlers::payroll::get_one))
        .route("/payroll/:id/status", put(handlers::payroll::update_status))
        // Pengaturan parameter berversi (migrasi 007): baca untuk
        // semua login; ubah HANYA Admin HR (versi baru, bukan timpa).
        .route("/parameter", get(handlers::parameter::list))
        .route("/parameter/riwayat", get(handlers::parameter::riwayat))
        .route("/parameter/referensi", get(handlers::parameter::referensi))
        .route("/parameter/:kunci", put(handlers::parameter::update))
        // Komponen gaji & penugasannya (migrasi 008): definisi DATA,
        // dinonaktifkan bukan dihapus (DELETE -> 405).
        .route("/komponen-gaji", get(handlers::komponen::list).post(handlers::komponen::create))
        .route("/komponen-gaji/:id", put(handlers::komponen::update)
            .delete(handlers::komponen::hapus_tidak_didukung))
        .route("/komponen-gaji/:id/status", put(handlers::komponen::update_status))
        .route("/komponen-gaji/penugasan/:id/status", put(handlers::komponen::status_penugasan))
        .route("/karyawan/:id/komponen", get(handlers::komponen::list_penugasan).post(handlers::komponen::upsert_penugasan))
        // Lembur (migrasi 009): DELETE -> 405 (gunakan Ditolak/Dibatalkan).
        .route("/lembur", get(handlers::lembur::list).post(handlers::lembur::create))
        .route("/lembur/:id", get(handlers::lembur::get_one).delete(handlers::lembur::hapus_tidak_didukung))
        .route("/lembur/:id/status", put(handlers::lembur::update_status))
        // Realisasi lembur (migrasi 024): pemilik/atasan mengisi jam
        // aktual selama pengajuan masih menunggu.
        .route("/lembur/:id/realisasi", put(handlers::lembur::update_realisasi))
        // Perintah lembur / SPL digital (migrasi 024): dibuat
        // atasan/HR, dibatalkan lewat perubahan status (bukan hapus).
        .route("/perintah-lembur", get(handlers::perintah::list).post(handlers::perintah::create))
        .route("/perintah-lembur/:id/status", put(handlers::perintah::update_status))
        // Kalender libur & master cuti (migrasi 010): libur dikelola
        // Admin HR/Manajer, dinonaktifkan bukan dihapus (405).
        .route("/kalender/libur", get(handlers::kalender::list_libur).post(handlers::kalender::create_libur))
        .route("/kalender/libur/:id", put(handlers::kalender::update_libur)
            .delete(handlers::kalender::hapus_libur_tidak_didukung))
        .route("/kalender/libur/:id/status", put(handlers::kalender::status_libur))
        // Flag lembur hari libur (migrasi 024): perusahaan menetapkan
        // hari libur tertentu bukan hari lembur.
        .route("/kalender/libur/:id/lembur-berlaku", put(handlers::kalender::set_lembur_berlaku))
        .route("/jenis-cuti", get(handlers::kalender::list_jenis))
        .route("/karyawan/:id/saldo-cuti", get(handlers::kalender::list_saldo))
        // Kontrak kerja (migrasi 011): DELETE -> 405.
        .route("/kontrak", get(handlers::kontrak::list).post(handlers::kontrak::create))
        .route("/kontrak/segera-berakhir", get(handlers::kontrak::segera_berakhir))
        .route("/kontrak/:id", get(handlers::kontrak::get_one)
            .delete(handlers::kontrak::hapus_tidak_didukung))
        .route("/kontrak/:id/status", put(handlers::kontrak::update_status))
        .route("/kontrak/:id/perpanjang", post(handlers::kontrak::perpanjang))
        .route("/lowongan", get(handlers::rekrutmen::list_lowongan).post(handlers::rekrutmen::create_lowongan))
        .route("/lowongan/:id", axum::routing::put(handlers::rekrutmen::update_lowongan))
        .route("/kandidat", get(handlers::rekrutmen::list_kandidat).post(handlers::rekrutmen::create_kandidat))
        .route("/kandidat/:id/tahap", put(handlers::rekrutmen::update_tahap))
        .route("/kinerja", get(handlers::kinerja::list).post(handlers::kinerja::create))
        // Rute statis sebelum pola dinamis kinerja.
        .route("/kinerja/ringkasan-tim", get(handlers::kinerja::ringkasan_tim))
        // Dokumen & upload (migrasi 005). HANYA di route-route ini
        // DefaultBodyLimit framework DINONAKTIFKAN: batas ukuran
        // ditegakkan handler sendiri saat membaca multipart secara
        // streaming (berkas > 5 MB dan total body > 25 MB → 413
        // PAYLOAD_TOO_LARGE format tunggal), supaya TIDAK ADA penolakan
        // 413 teks bawaan framework yang mendahului handler. Route
        // non-upload tidak dilapisi apa pun — perilaku bawaannya utuh.
        .route("/karyawan/:id/dokumen", get(handlers::dokumen::list_karyawan)
            .post(handlers::dokumen::upload_karyawan).layer(DefaultBodyLimit::disable()))
        .route("/kandidat/:id/dokumen", get(handlers::dokumen::list_kandidat)
            .post(handlers::dokumen::upload_kandidat).layer(DefaultBodyLimit::disable()))
        .route("/cuti/:id/dokumen", get(handlers::dokumen::list_cuti)
            .post(handlers::dokumen::upload_cuti).layer(DefaultBodyLimit::disable()))
        .route("/perjalanan/:id/dokumen", get(handlers::dokumen::list_perjalanan)
            .post(handlers::dokumen::upload_perjalanan).layer(DefaultBodyLimit::disable()))
        .route("/dokumen/:id/unduh", get(handlers::dokumen::unduh))
        .route("/dokumen/:id", axum::routing::delete(handlers::dokumen::arsip))
        .route("/dokumen/:id/pulihkan", put(handlers::dokumen::pulihkan))
        // Upah minimum UMP/UMK (migrasi 014): master Admin HR,
        // dinonaktifkan bukan dihapus (DELETE -> 405).
        .route("/upah-minimum", get(handlers::upah::list).post(handlers::upah::create))
        .route("/upah-minimum/provinsi", get(handlers::upah::provinsi))
        .route("/upah-minimum/peringatan", get(handlers::upah::peringatan))
        .route("/upah-minimum/:id", put(handlers::upah::update)
            .delete(handlers::upah::hapus_tidak_didukung))
        .route("/upah-minimum/:id/status", put(handlers::upah::update_status))
        // Impor karyawan CSV (Admin HR) + template unduhan — rute
        // statis SEBELUM /karyawan/:id tidak bentrok karena segmen
        // berbeda; /karyawan/impor tetap didaftarkan eksplisit.
        .route("/karyawan/impor/template", get(handlers::karyawan::template_impor))
        .route("/karyawan/impor", post(handlers::karyawan::impor).layer(DefaultBodyLimit::disable()))
        // Riwayat karier & surat peringatan (migrasi 015) — panel
        // karyawan; DELETE -> 405 (SP dicabut/diarsipkan).
        .route("/karyawan/:id/karier", get(handlers::karier::list_karier).post(handlers::karier::create_karier))
        .route("/karyawan/:id/karier/:spid", put(handlers::karier::update_karier)
            .delete(handlers::karier::hapus_tidak_didukung))
        .route("/karyawan/:id/sp", get(handlers::karier::list_sp).post(handlers::karier::create_sp))
        .route("/karyawan/:id/sp/:spid", put(handlers::karier::update_sp)
            .delete(handlers::karier::hapus_tidak_didukung))
        .route("/karyawan/:id/sp/:spid/status", put(handlers::karier::update_status_sp))
        .route("/surat-peringatan/berlaku", get(handlers::karier::list_sp_berlaku))
        // Klaim & kasbon (migrasi 016): klaim berjenjang generik;
        // DELETE -> 405 (dibatalkan lewat status).
        .route("/kategori-klaim", get(handlers::klaim::list_kategori).post(handlers::klaim::create_kategori))
        .route("/kategori-klaim/:id/status", put(handlers::klaim::status_kategori))
        .route("/klaim", get(handlers::klaim::list_klaim).post(handlers::klaim::create_klaim))
        .route("/klaim/:id", axum::routing::delete(handlers::klaim::hapus_tidak_didukung))
        .route("/klaim/:id/status", put(handlers::klaim::update_status_klaim))
        .route("/klaim/:id/dokumen", get(handlers::dokumen::list_klaim)
            .post(handlers::dokumen::upload_klaim).layer(DefaultBodyLimit::disable()))
        .route("/kasbon", get(handlers::klaim::list_kasbon).post(handlers::klaim::create_kasbon))
        .route("/kasbon/:id", put(handlers::klaim::update_kasbon)
            .delete(handlers::klaim::hapus_tidak_didukung))
        .route("/kasbon/:id/batalkan", post(handlers::klaim::batalkan_kasbon))
        // Slip gaji milik akun login (self-service).
        .route("/payroll/saya", get(handlers::payroll::saya))
        // Rekap PPh tahunan gaya 1721-A1 (rekap internal).
        .route("/rekap-pajak", get(handlers::rekap::list))
        .route("/rekap-pajak/ekspor", get(handlers::rekap::export_csv))
        // Audit log (migrasi 017) — khusus Admin HR.
        .route("/audit", get(handlers::audit::list))
        .route("/audit/entitas", get(handlers::audit::entitas))
        // Cabang (migrasi 018) — master data ringan, BUKAN
        // multi-tenant; DELETE -> 405 (nonaktifkan lewat status).
        .route("/cabang", get(handlers::cabang::list).post(handlers::cabang::create))
        .route("/cabang/:id", put(handlers::cabang::update)
            .delete(handlers::cabang::hapus_tidak_didukung))
        .route("/cabang/:id/status", put(handlers::cabang::set_aktif))
        // THR (migrasi 019): jadwal + penerima snapshot;
        // DELETE -> 405.
        .route("/thr", get(handlers::thr::list).post(handlers::thr::create))
        .route("/thr/:id", get(handlers::thr::detail)
            .delete(handlers::thr::hapus_tidak_didukung))
        .route("/thr/:id/penerima", get(handlers::thr::penerima))
        .route("/thr/:id/hitung-ulang", post(handlers::thr::hitung_ulang))
        .route("/thr/:id/status", put(handlers::thr::update_status))
        // Pesangon (migrasi 020): referensi PP 35/2021 +
        // kalkulator + catatan; DELETE -> 405.
        .route("/pesangon/referensi", get(handlers::pesangon::referensi))
        .route("/pesangon/hitung", post(handlers::pesangon::hitung_preview))
        .route("/pesangon", get(handlers::pesangon::list).post(handlers::pesangon::create))
        .route("/pesangon/:id", axum::routing::delete(handlers::pesangon::hapus_tidak_didukung))
        .route("/pesangon/:id/status", put(handlers::pesangon::update_status))
        // Pelatihan & sertifikasi (migrasi 021) + dokumen
        // sertifikat (pemilik PELATIHAN); DELETE -> 405.
        .route("/pelatihan", get(handlers::pelatihan::list).post(handlers::pelatihan::create))
        .route("/pelatihan/:id", put(handlers::pelatihan::update)
            .delete(handlers::pelatihan::hapus_tidak_didukung))
        .route("/pelatihan/:id/dokumen", get(handlers::dokumen::list_pelatihan)
            .post(handlers::dokumen::upload_pelatihan).layer(DefaultBodyLimit::disable()))
        // Permintaan hak subjek data UU PDP (migrasi 022) —
        // khusus Admin HR; DELETE -> 405.
        .route("/pdp", get(handlers::pdp::list).post(handlers::pdp::create))
        .route("/pdp/:id", axum::routing::delete(handlers::pdp::hapus_tidak_didukung))
        .route("/pdp/:id/status", put(handlers::pdp::update_status))
        .route("/health", get(|| async { axum::Json(serde_json::json!({ "status": "ok" })) }));

    Router::new().nest("/api", api).layer(cors).with_state(state)
        // Rute tak dikenal pun menjawab dengan format error tunggal.
        .fallback(|| async {
            crate::error::AppError::respons(axum::http::StatusCode::NOT_FOUND, "NOT_FOUND", "Alamat API tidak ditemukan.")
        })
}

/// Bangun state + app dari DATABASE_URL: koneksi, migrasi berversi, seed.
pub async fn init_app(database_url: &str, jwt_secret: String) -> Router {
    // upload_dir dibaca SEBELUM await pertama agar pemanggil (termasuk
    // test yang menyetel env per proses) mendapat nilai yang konsisten.
    let upload_dir = std::env::var("UPLOAD_DIR").unwrap_or_else(|_| "uploads".to_string());
    if let Err(e) = std::fs::create_dir_all(&upload_dir) {
        eprintln!("[karsa-api] folder unggahan {upload_dir} gagal dibuat: {e}");
    }
    let db = db::connect(database_url).await.expect("koneksi database gagal");
    services::seed::seed_if_empty(db.clone()).await.expect("seed gagal");
    // Seed jam kerja idempotent tersendiri: DB lama yang ter-upgrade
    // (sudah berisi user) tetap mendapat pola tetap + shift bawaan.
    services::seed::seed_jam_kerja(db.clone()).await.expect("seed jam kerja gagal");
    // Seed referensi pengembangan Indonesia (migrasi 007-012):
    // parameter bawaan, tabel referensi pajak, master jenis cuti,
    // hari libur 2026, pemetaan data lama, dan data contoh testing —
    // semuanya idempotent per tabel/kuncinya sendiri.
    services::seed_referensi::seed_semua(db.clone()).await.expect("seed referensi gagal");
    build_app(AppState { db, jwt_secret, upload_dir })
}
