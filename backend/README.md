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
- `src/services/` — logika bisnis (dashboard agregat, hitung payroll, seed,
  dan `validasi.rs`: validator terpusat semua input tulis).
- `src/error.rs` — format error tunggal API
  `{error:{code,message}}` + extractor `ValidJson` (body rusak → 400
  dalam format yang sama); detail DB/internal hanya di log server.
- `src/handlers/` — handler Axum per domain; tidak menulis query sama sekali.
- `src/db.rs` — koneksi + runner migrasi berversi eksplisit multi-dialek;
  satu-satunya pemakai sqlx langsung di kode aplikasi.

## Migrasi

Berkas `.sql` berversi per dialek di `migrations/mysql/` &
`migrations/sqlite/`: `001_init.sql` (skema awal), `002_snapshot.sql`
(kolom snapshot teks untuk riwayat payroll/cuti/absensi/kinerja/kandidat
+ backfill baris lama dari master), `003_akun_aktif.sql` (kolom
`users.aktif`, bawaan aktif), `004_jam_kerja.sql` (tabel `jam_kerja`
& `roster` + kolom snapshot jadwal & keterangan di absensi + backfill
baris lama ke pola tetap 08:00–17:00), dan `005_dokumen.sql` (tabel
`dokumen` untuk dokumen pendukung karyawan/kandidat/cuti). Runner di `src/db.rs` memilih folder
dari skema `DATABASE_URL`, menjalankan per pernyataan, dan mencatat ke
tabel `schema_migrations`. Tidak ada sinkronisasi skema otomatis dari entity.

Catatan API: tidak ada DELETE karyawan — `DELETE /karyawan/:id` menjawab
405; gunakan `PUT /karyawan/:id/status` (Admin HR) untuk
mengaktifkan/menonaktifkan. Divisi dinamis: `GET /karyawan/divisi`.
**Tidak ada register publik** — akun hanya dibuat Admin HR lewat
`/api/pengguna` (+ `PUT /api/pengguna/:id`, `.../sandi`, `.../status`);
user login bisa ganti sandi sendiri di `PUT /api/auth/sandi`. Jam kerja:
`/api/jam-kerja` & `/api/roster` (tulis: Admin HR & Manajer). Dokumen:
`005_dokumen.sql` (tabel `dokumen`) — unggah
`POST /api/{karyawan,kandidat,cuti}/:id/dokumen` (multipart),
daftar `GET` di path yang sama, unduh `GET /api/dokumen/:id/unduh`,
arsip `DELETE /api/dokumen/:id` & pulih `PUT /api/dokumen/:id/pulihkan`
(Admin HR). Berkas fisik di folder env `UPLOAD_DIR` (bawaan `uploads/`,
ter-gitignore); detail aturan di `../PENJELASAN_KODE.md` §13.

## Test

```bash
cargo test   # bawaan: SQLite file temp per test

KARSA_TEST_BACKEND=mysql KARSA_TEST_MYSQL_BASE='mysql://karsa:<password>@127.0.0.1:3306' cargo test
             # MySQL: database karsa_test_* unik per test di server tsb.
```

Hasil terverifikasi 2026-11-03: suite sama hijau **9/9 integrasi + 2/2
unit** di MySQL 8.0.44 maupun SQLite (termasuk tes nonaktif & divisi
dinamis, validator & format error, dan snapshot riwayat).

Catatan payroll: perhitungan contoh — tunjangan 10%, BPJS Kesehatan 1%, BPJS Ketenagakerjaan 2%,
PPh21 5% dari (gaji pokok + tunjangan) bila bruto > Rp5.000.000, selain itu 0.
