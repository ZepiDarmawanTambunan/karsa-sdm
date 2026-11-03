# KARSA SDM — Backend

Rust + Axum + SeaORM (di atas sqlx). Database dipilih dari skema
`DATABASE_URL`: **MySQL 8 (utama, teruji 8.0.44)** atau SQLite (opsi dev cepat).

## Menjalankan

```bash
cp .env.example .env   # isi DATABASE_URL mysql://... + password dev Anda
export PATH="$HOME/.cargo/bin:$PATH"
export TMPDIR=~/workspace/.tmp
export CARGO_TARGET_DIR=~/workspace/karsa-sdm/backend/target
cargo run              # http://localhost:8080, API di /api
```

Untuk SQLite: `DATABASE_URL=sqlite://karsa.db?mode=rwc` di `.env`.

Akun seed (dibuat otomatis saat `users` kosong): `admin@karsa.id/admin123` (Admin HR),
`manajer@karsa.id/manajer123` (Manajer), `karyawan@karsa.id/karyawan123` (Karyawan).

## Arsitektur berlapis

- `src/entities/` — entity SeaORM per tabel (users, karyawan, absensi, cuti, payroll, lowongan, kandidat, kinerja, onboarding).
- `src/repositories/` — SATU-SATUNYA lapisan yang menulis query SeaORM. Handler/Service memanggil Repository.
- `src/services/` — logika bisnis (dashboard agregat, hitung payroll, seed).
- `src/handlers/` — handler Axum per domain; tidak menulis query sama sekali.
- `src/db.rs` — koneksi + runner migrasi berversi eksplisit multi-dialek;
  satu-satunya pemakai sqlx langsung di kode aplikasi.

## Migrasi

Berkas `.sql` berversi per dialek: `migrations/mysql/001_init.sql`
(AUTO_INCREMENT, InnoDB, utf8mb4) dan `migrations/sqlite/001_init.sql`
(AUTOINCREMENT). Runner di `src/db.rs` memilih folder dari skema
`DATABASE_URL`, menjalankan per pernyataan, dan mencatat ke tabel
`schema_migrations`. Tidak ada sinkronisasi skema otomatis dari entity.

## Test

```bash
cargo test   # bawaan: SQLite file temp per test

KARSA_TEST_BACKEND=mysql KARSA_TEST_MYSQL_BASE='mysql://karsa:<password>@127.0.0.1:3306' cargo test
             # MySQL: database karsa_test_* unik per test di server tsb.
```

Hasil terverifikasi 2026-11-03: suite sama hijau 6/6 integrasi + 2/2 unit
di MySQL 8.0.44 maupun SQLite.

Catatan payroll: perhitungan contoh — tunjangan 10%, BPJS Kesehatan 1%, BPJS Ketenagakerjaan 2%,
PPh21 5% dari (gaji pokok + tunjangan) bila bruto > Rp5.000.000, selain itu 0.
