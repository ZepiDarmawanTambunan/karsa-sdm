# KARSA SDM — Website Manajemen SDM

Sistem manajemen SDM (HRMS) bergaya retro space-age 70-an: Dashboard, Karyawan,
Absensi, Cuti & Izin, Payroll, Rekrutmen, Kinerja, dan halaman Referensi Desain.
Penjelasan arsitektur lengkap ada di [PENJELASAN_KODE.md](PENJELASAN_KODE.md).

- **Backend:** Rust — Axum + SeaORM (ORM hanya di lapisan Repository) di atas sqlx
- **Frontend:** Next.js 15 + zustand
- **Database utama:** MySQL 8 — **teruji end-to-end di MySQL 8.0.44** (lihat "Verifikasi")
- **Database opsi:** SQLite (berkas) untuk dev cepat tanpa server DB

Database dipilih dari skema `DATABASE_URL`: `mysql://...` memakai migrasi
`backend/migrations/mysql/`, `sqlite://...` memakai `backend/migrations/sqlite/`.
Keduanya dicatat di tabel `schema_migrations` yang sama; tidak ada sinkronisasi
skema otomatis dari entity.

## Prasyarat

- Rust stable (via rustup: `curl https://sh.rustup.rs -sSf | sh`)
- Node.js 20+ / npm
- MySQL 8 (lokal atau via Docker Compose) untuk jalur utama

## Menjalankan lokal dengan MySQL (jalur utama)

Siapkan database + user aplikasi di MySQL Anda (sebagai admin MySQL):

```sql
CREATE DATABASE karsa_db CHARACTER SET utf8mb4;
CREATE USER 'karsa'@'%' IDENTIFIED BY '<password-dev-anda>';
GRANT ALL PRIVILEGES ON karsa_db.* TO 'karsa'@'%';
```

Terminal 1 — backend (port 8080):

```bash
cd backend
cp .env.example .env        # isi DATABASE_URL mysql:// + password dev Anda
export PATH="$HOME/.cargo/bin:$PATH"
cargo run                   # migrasi + seed berjalan otomatis saat pertama kali
```

Terminal 2 — frontend (port 3000):

```bash
cd web
cp .env.example .env.local  # NEXT_PUBLIC_API_URL=http://localhost:8080/api
npm install
npm run dev                 # atau: npm run build && npm run start
```

Buka http://localhost:3000 dan masuk dengan akun seed di bawah.

### Opsi SQLite (dev cepat)

Di `backend/.env`, pakai `DATABASE_URL=sqlite://karsa.db?mode=rwc` — tidak
perlu server database; migrasi dialek SQLite berjalan otomatis.

## Menjalankan dengan Docker Compose (laptop/VPS)

```bash
JWT_SECRET=<secret-acak> MYSQL_PASSWORD=<password-db> docker compose up --build
```

Web di port 3000, API di port 8080, API terhubung ke layanan MySQL compose
(`karsa_db`). Compose belum dijalankan di VM agent (tidak ada runtime
kontainer terverifikasi di sana) — uji di laptop/VPS Anda.

## Akun seed (WAJIB diganti setelah login pertama di pemakaian nyata)

| Email | Password | Peran |
|---|---|---|
| admin@karsa.id | admin123 | Admin HR (Rani Kusuma) |
| manajer@karsa.id | manajer123 | Manajer (Budi Santoso) |
| karyawan@karsa.id | karyawan123 | Karyawan |

Seed juga memuat 16 karyawan contoh (divisi Produksi, Pemasaran, Keuangan,
Teknologi, Operasional), absensi 7 hari terakhir, 2 pengajuan cuti menunggu,
4 lowongan aktif dengan kandidat di semua tahap, data kinerja, dan 3 progres
onboarding. Seed hanya berjalan bila tabel `users` masih kosong.

## Pengujian backend

```bash
cd backend && cargo test    # bawaan: SQLite (file temp unik per test)

# Suite yang sama di MySQL (server harus jalan; user butuh hak CREATE
# untuk database pola karsa_test_%):
KARSA_TEST_BACKEND=mysql \
KARSA_TEST_MYSQL_BASE='mysql://karsa:<password>@127.0.0.1:3306' \
  cargo test
# Setelah suite MySQL, bersihkan: DROP DATABASE untuk tiap karsa_test_% .
```

## Verifikasi (2026-11-03, VM agent, oleh koordinator)

- **MySQL 8.0.44 asli:** migrasi dari database kosong membentuk 9 tabel
  aplikasi + `schema_migrations` (001_init tercatat); seed penuh.
  `cargo test` **6/6 tes integrasi + 2/2 unit hijau di MySQL**;
  E2E curl **16/16 langkah** sesuai harapan (login 200/401, dashboard dari
  DB 16/10/1/4/2, buat karyawan 200, cuti 403 untuk Karyawan lalu 200
  Disetujui oleh Admin, ekspor CSV 200, generate payroll gaji Rp8 jt →
  bersih **Rp8.120.000** — identik dengan SQLite, kandidat dimajukan 200);
  uji browser lokal di atas backend MySQL lulus (login → dashboard →
  aksi) dengan 0 error konsol aplikasi.
- **SQLite (regresi):** `cargo test` suite yang sama **6/6 + 2/2 hijau**;
  E2E & uji browser Fase 1 sebelumnya juga lulus di SQLite.
- Frontend `npm run build` lolos.

## Batas jujur

- **Docker Compose belum dijalankan di VM agent** (tidak ada runtime
  kontainer terverifikasi di sini) — compose ditulis untuk laptop/VPS user,
  sekarang dengan api yang benar-benar membaca `DATABASE_URL` MySQL.
- **PPh 21 adalah perhitungan contoh** yang disederhanakan & terdokumentasi
  di `backend/src/services/payroll.rs`, bukan perhitungan pajak resmi (TER/DJP).
- Google Fonts (Fraunces) gagal dimuat dari Chromium uji lokal karena egress
  sandbox VM; di jaringan normal termuat, dan fallback serif tetap terbaca.
- Belum ada: push GitHub (menunggu permintaan user), deploy publik, lupa
  password via email, dan ekspor selain CSV cuti.
