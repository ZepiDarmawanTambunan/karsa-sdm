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

## Keputusan penting (ronde 2026-11-03 sore)

- **Tidak ada fitur hapus untuk data berelasi.** Karyawan tidak bisa
  dihapus (`DELETE /karyawan/:id` → **405**); penggantinya
  `PUT /karyawan/:id/status` (hanya Admin HR) untuk
  mengaktifkan/menonaktifkan. Karyawan Nonaktif: riwayatnya tetap utuh &
  terbaca, tidak dihitung di total dashboard, dilewati generate payroll,
  dan ditolak saat check-in / mengajukan cuti baru.
- **Semua data dinamis dari database.** Daftar divisi tidak hardcode:
  `GET /karyawan/divisi` (distinct dari tabel karyawan); form karyawan
  memakai combobox — divisi baru bisa lahir dari data. Yang tetap
  konstanta hanyalah enum alur kerja (status, tahap, peran) dan halaman
  Referensi Desain yang statis menurut sifatnya (berlabel jelas).
- **Format error tunggal** di semua endpoint:
  `{ "error": { "code": "...", "message": "..." } }` (400/401/403/404/
  405/409/500), pesan Bahasa Indonesia, detail internal tidak dibocorkan.
  Validator terpusat di lapisan Service (`services/validasi.rs`):
  email valid & unik (duplikat → 409), tanggal konsisten, gaji > 0,
  skor 0–100, enum sah, periode `YYYY-MM`, relasi tak ditemukan → 404.
- **Snapshot riwayat (migrasi 002):** payroll, cuti, absensi, kinerja,
  dan kandidat menyimpan salinan teks nama/divisi/jabatan/judul lowongan
  saat catatan dibuat — riwayat tidak berubah walau data master berubah.

## Verifikasi (2026-11-03, VM agent, oleh koordinator)

- **Ronde nonaktif + dinamis + validator + snapshot (sore):**
  `cargo test` **9/9 tes integrasi + 2/2 unit hijau di MySQL 8.0.44 DAN
  di SQLite** (suite sama, termasuk tes baru nonaktif/divisi dinamis,
  validator/format error, dan snapshot). Migrasi **002_snapshot teruji
  dari DB kosong (001→002) di kedua dialek**, dan teruji sebagai upgrade
  di `karsa_db` yang sudah berisi data 001 (baris lama ter-backfill:
  absensi 105/105, cuti 5/5, kandidat 9/9). E2E curl di MySQL **30/30
  langkah PASS** (divisi baru "Logistik" muncul dari endpoint & filter,
  DELETE → 405, nonaktifkan oleh Manajer → 403, total dashboard turun
  tepat 1 saat dinonaktifkan, check-in & cuti Nonaktif ditolak 400,
  payroll melewati Nonaktif & memuat lagi setelah diaktifkan, payroll
  lama tetap snapshot divisi "Logistik" + bersih Rp8.120.000 setelah
  master diubah, email duplikat → 409). Uji browser lokal **13/13 PASS,
  0 error konsol aplikasi** (tidak ada tombol "Hapus"; klik Nonaktifkan →
  badge Nonaktif; filter status Nonaktif; Aktifkan kembali). Frontend
  `npm run build` lolos.
- **Ronde MySQL (siang):** migrasi dari database kosong membentuk 9 tabel
  aplikasi + `schema_migrations` (001_init tercatat); seed penuh.
  `cargo test` saat itu 6/6 + 2/2 hijau di MySQL & SQLite; E2E curl 16/16
  (termasuk payroll gaji Rp8 jt → bersih **Rp8.120.000**, identik antar
  backend); uji browser di atas backend MySQL lulus.

## Batas jujur

- **Docker Compose belum dijalankan di VM agent** (tidak ada runtime
  kontainer terverifikasi di sini) — compose ditulis untuk laptop/VPS user,
  sekarang dengan api yang benar-benar membaca `DATABASE_URL` MySQL.
- **PPh 21 adalah perhitungan contoh** yang disederhanakan & terdokumentasi
  di `backend/src/services/payroll.rs`, bukan perhitungan pajak resmi (TER/DJP).
- Google Fonts (Fraunces) gagal dimuat dari Chromium uji lokal karena egress
  sandbox VM; di jaringan normal termuat, dan fallback serif tetap terbaca.
- Repo GitHub privat sudah ter-push untuk rilis sebelumnya; perubahan
  ronde nonaktif/dinamis/validator/snapshot ini baru **commit lokal**,
  belum di-push (menunggu perintah user). Belum ada: deploy publik, lupa
  password via email, dan ekspor selain CSV cuti.
