//! Koneksi DB + runner migrasi berversi eksplisit (multi-dialek).
//!
//! Database dipilih dari skema `DATABASE_URL`:
//! - `mysql://...`  -> MySQL 8 (target utama), migrasi dari `migrations/mysql/`
//! - `sqlite://...` -> SQLite (opsi dev cepat), migrasi dari `migrations/sqlite/`
//!
//! Migrasi = berkas .sql berversi per dialek yang disematkan di sini
//! secara eksplisit, dijalankan berurutan per pernyataan, dan dicatat di
//! tabel `schema_migrations` (version, applied_at). Berkas yang sudah
//! tercatat tidak dijalankan ulang (idempotent). TIDAK ada sinkronisasi
//! skema otomatis dari entity SeaORM.
//!
//! sqlx di file ini hanya fondasi driver untuk menjalankan migrasi;
//! seluruh CRUD aplikasi berjalan lewat SeaORM di lapisan Repository
//! (SeaORM sendiri memakai driver sqlx yang sesuai dengan URL).

use sea_orm::{Database, DatabaseConnection};
use sqlx::mysql::{MySqlConnectOptions, MySqlPoolOptions};
use sqlx::sqlite::{SqliteConnectOptions, SqlitePoolOptions};
use sqlx::{Executor, MySql, Pool, Sqlite};
use std::str::FromStr;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Dialect {
    Mysql,
    Sqlite,
}

pub fn dialect_of(database_url: &str) -> Dialect {
    if database_url.starts_with("mysql://") || database_url.starts_with("mysql:") {
        Dialect::Mysql
    } else {
        Dialect::Sqlite
    }
}

/// Daftar migrasi berversi per dialek, berurutan. Tambahkan entri baru
/// di akhir untuk migrasi berikutnya (jangan ubah isi migrasi yang
/// sudah terapan); setiap versi wajib punya padanan di kedua dialek.
pub const MIGRATIONS_MYSQL: &[(&str, &str)] = &[
    ("001_init", include_str!("../migrations/mysql/001_init.sql")),
    ("002_snapshot", include_str!("../migrations/mysql/002_snapshot.sql")),
    ("003_akun_aktif", include_str!("../migrations/mysql/003_akun_aktif.sql")),
    ("004_jam_kerja", include_str!("../migrations/mysql/004_jam_kerja.sql")),
    ("005_dokumen", include_str!("../migrations/mysql/005_dokumen.sql")),
    ("006_perjalanan_dinas", include_str!("../migrations/mysql/006_perjalanan_dinas.sql")),
    ("007_parameter", include_str!("../migrations/mysql/007_parameter.sql")),
    ("008_payroll_resmi", include_str!("../migrations/mysql/008_payroll_resmi.sql")),
    ("009_lembur", include_str!("../migrations/mysql/009_lembur.sql")),
    ("010_kalender_cuti", include_str!("../migrations/mysql/010_kalender_cuti.sql")),
    ("011_kontrak", include_str!("../migrations/mysql/011_kontrak.sql")),
    ("012_persetujuan", include_str!("../migrations/mysql/012_persetujuan.sql")),
    ("013_gender_wilayah_lokasi", include_str!("../migrations/mysql/013_gender_wilayah_lokasi.sql")),
    ("014_upah_minimum", include_str!("../migrations/mysql/014_upah_minimum.sql")),
    ("015_karier_sp", include_str!("../migrations/mysql/015_karier_sp.sql")),
    ("016_klaim_kasbon", include_str!("../migrations/mysql/016_klaim_kasbon.sql")),
    ("017_audit_log", include_str!("../migrations/mysql/017_audit_log.sql")),
    ("018_cabang", include_str!("../migrations/mysql/018_cabang.sql")),
    ("019_thr", include_str!("../migrations/mysql/019_thr.sql")),
    ("020_pesangon", include_str!("../migrations/mysql/020_pesangon.sql")),
    ("021_pelatihan", include_str!("../migrations/mysql/021_pelatihan.sql")),
    ("022_pdp", include_str!("../migrations/mysql/022_pdp.sql")),
    ("023_absensi_foto", include_str!("../migrations/mysql/023_absensi_foto.sql")),
    ("024_aturan_lembur_rekap", include_str!("../migrations/mysql/024_aturan_lembur_rekap.sql")),
];
pub const MIGRATIONS_SQLITE: &[(&str, &str)] = &[
    ("001_init", include_str!("../migrations/sqlite/001_init.sql")),
    ("002_snapshot", include_str!("../migrations/sqlite/002_snapshot.sql")),
    ("003_akun_aktif", include_str!("../migrations/sqlite/003_akun_aktif.sql")),
    ("004_jam_kerja", include_str!("../migrations/sqlite/004_jam_kerja.sql")),
    ("005_dokumen", include_str!("../migrations/sqlite/005_dokumen.sql")),
    ("006_perjalanan_dinas", include_str!("../migrations/sqlite/006_perjalanan_dinas.sql")),
    ("007_parameter", include_str!("../migrations/sqlite/007_parameter.sql")),
    ("008_payroll_resmi", include_str!("../migrations/sqlite/008_payroll_resmi.sql")),
    ("009_lembur", include_str!("../migrations/sqlite/009_lembur.sql")),
    ("010_kalender_cuti", include_str!("../migrations/sqlite/010_kalender_cuti.sql")),
    ("011_kontrak", include_str!("../migrations/sqlite/011_kontrak.sql")),
    ("012_persetujuan", include_str!("../migrations/sqlite/012_persetujuan.sql")),
    ("013_gender_wilayah_lokasi", include_str!("../migrations/sqlite/013_gender_wilayah_lokasi.sql")),
    ("014_upah_minimum", include_str!("../migrations/sqlite/014_upah_minimum.sql")),
    ("015_karier_sp", include_str!("../migrations/sqlite/015_karier_sp.sql")),
    ("016_klaim_kasbon", include_str!("../migrations/sqlite/016_klaim_kasbon.sql")),
    ("017_audit_log", include_str!("../migrations/sqlite/017_audit_log.sql")),
    ("018_cabang", include_str!("../migrations/sqlite/018_cabang.sql")),
    ("019_thr", include_str!("../migrations/sqlite/019_thr.sql")),
    ("020_pesangon", include_str!("../migrations/sqlite/020_pesangon.sql")),
    ("021_pelatihan", include_str!("../migrations/sqlite/021_pelatihan.sql")),
    ("022_pdp", include_str!("../migrations/sqlite/022_pdp.sql")),
    ("023_absensi_foto", include_str!("../migrations/sqlite/023_absensi_foto.sql")),
    ("024_aturan_lembur_rekap", include_str!("../migrations/sqlite/024_aturan_lembur_rekap.sql")),
];

fn migrations_for(d: Dialect) -> &'static [(&'static str, &'static str)] {
    match d {
        Dialect::Mysql => MIGRATIONS_MYSQL,
        Dialect::Sqlite => MIGRATIONS_SQLITE,
    }
}

/// Potong skrip SQL menjadi pernyataan-pernyataan tunggal.
/// Migrasi proyek ini hanya berisi DDL sederhana (tanpa `;` di dalam
/// literal string / prosedur), jadi pemotongan naif aman dan membuat
/// runner bekerja sama di MySQL (yang menolak multi-pernyataan dalam
/// satu query biasa) maupun SQLite. Baris komentar `--` dibuang.
fn split_statements(sql: &str) -> Vec<String> {
    let no_comments: String = sql
        .lines()
        .filter(|l| !l.trim_start().starts_with("--"))
        .collect::<Vec<_>>()
        .join("\n");
    no_comments
        .split(';')
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect()
}

async fn run_migrations_mysql(database_url: &str) -> Result<(), sqlx::Error> {
    let opts = MySqlConnectOptions::from_str(database_url)?;
    let pool: Pool<MySql> = MySqlPoolOptions::new()
        .max_connections(1)
        .connect_with(opts)
        .await?;
    pool.execute(
        "CREATE TABLE IF NOT EXISTS schema_migrations (version VARCHAR(191) PRIMARY KEY, applied_at DATETIME NOT NULL)",
    )
    .await?;
    for (version, sql) in migrations_for(Dialect::Mysql) {
        let applied: Option<(String,)> =
            sqlx::query_as("SELECT version FROM schema_migrations WHERE version = ?")
                .bind(version)
                .fetch_optional(&pool)
                .await?;
        if applied.is_some() {
            continue;
        }
        for stmt in split_statements(sql) {
            pool.execute(stmt.as_str()).await?;
        }
        sqlx::query("INSERT INTO schema_migrations (version, applied_at) VALUES (?, NOW())")
            .bind(version)
            .execute(&pool)
            .await?;
    }
    pool.close().await;
    Ok(())
}

async fn run_migrations_sqlite(database_url: &str) -> Result<(), sqlx::Error> {
    let opts = SqliteConnectOptions::from_str(database_url)?.create_if_missing(true);
    let pool: Pool<Sqlite> = SqlitePoolOptions::new()
        .max_connections(1)
        .connect_with(opts)
        .await?;
    pool.execute(
        "CREATE TABLE IF NOT EXISTS schema_migrations (version TEXT PRIMARY KEY, applied_at TEXT NOT NULL)",
    )
    .await?;
    for (version, sql) in migrations_for(Dialect::Sqlite) {
        let applied: Option<(String,)> =
            sqlx::query_as("SELECT version FROM schema_migrations WHERE version = ?")
                .bind(version)
                .fetch_optional(&pool)
                .await?;
        if applied.is_some() {
            continue;
        }
        for stmt in split_statements(sql) {
            pool.execute(stmt.as_str()).await?;
        }
        sqlx::query(
            "INSERT INTO schema_migrations (version, applied_at) VALUES (?, datetime('now'))",
        )
        .bind(version)
        .execute(&pool)
        .await?;
    }
    pool.close().await;
    Ok(())
}

pub async fn run_migrations(database_url: &str) -> Result<(), sqlx::Error> {
    match dialect_of(database_url) {
        Dialect::Mysql => run_migrations_mysql(database_url).await,
        Dialect::Sqlite => run_migrations_sqlite(database_url).await,
    }
}

pub async fn connect(database_url: &str) -> Result<DatabaseConnection, sea_orm::DbErr> {
    run_migrations(database_url)
        .await
        .map_err(|e| sea_orm::DbErr::Custom(format!("migrasi gagal: {e}")))?;
    let db = Database::connect(database_url).await?;
    Ok(db)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dialek_dari_skema_url() {
        assert_eq!(dialect_of("mysql://u:p@127.0.0.1:3306/karsa_db"), Dialect::Mysql);
        assert_eq!(dialect_of("sqlite://karsa.db?mode=rwc"), Dialect::Sqlite);
    }

    #[test]
    fn potong_pernyataan_migrasi() {
        let sql = "-- komentar\nCREATE TABLE a (id INT);\nCREATE TABLE b (id INT);";
        let v = split_statements(sql);
        assert_eq!(v.len(), 2);
        assert!(v[0].starts_with("CREATE TABLE a"));
    }
}
