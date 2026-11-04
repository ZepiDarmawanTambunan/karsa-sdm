# KARSA SDM — Website Manajemen SDM

Sistem manajemen SDM (HRMS) bergaya retro space-age 70-an: Dashboard, Karyawan,
Absensi, Cuti & Izin, Perjalanan Dinas, Payroll, Rekrutmen, Kinerja, dan halaman Referensi Desain.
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
- **Akun hanya dibuat Admin HR — register publik TIDAK ada (keputusan
  user 2026-11-04: "Biar admin yang buat akun nya").** Tidak ada endpoint
  maupun halaman pendaftaran mandiri; halaman login tidak menampilkan
  tautan daftar. Manajemen akun di halaman **Pengguna** (menu hanya
  tampil untuk Admin HR; backend penegak sebenarnya): buat akun
  (nama/email/sandi awal min. 8/peran/tautan karyawan opsional — satu
  karyawan maks. satu akun), ubah akun, reset sandi oleh Admin (jalur
  pemulihan resmi karena email belum tersambung), dan **nonaktifkan**
  (akun tidak pernah dihapus). Migrasi **003** menambah kolom
  `users.aktif`. Akun nonaktif: login ditolak 401 berpesan jelas, dan
  token yang sudah beredar **langsung mati** karena setiap request
  memeriksa status user di database. Pengaman anti-lockout: Admin tidak
  bisa menonaktifkan dirinya sendiri, dan Admin HR aktif terakhir tidak
  bisa dinonaktifkan/diturunkan perannya. User yang login juga bisa
  mengganti sandinya sendiri (`PUT /auth/sandi`, verifikasi sandi lama).
- **Absensi mendukung jam kerja TETAP (fixed) dan SHIFT (migrasi 004).**
  Tabel `jam_kerja` (nama unik, tipe `TETAP`/`SHIFT`, jam masuk/keluar
  `HH:MM`, `lintas_hari` untuk shift malam, toleransi terlambat,
  `hari_kerja` untuk tipe TETAP, kolom `aktif` — pola berelasi
  dinonaktifkan, bukan dihapus) dan tabel `roster` (karyawan + tanggal +
  shift; pasangan yang sama dipasang ulang = shift diganti/upsert).
  Resolusi saat check-in: **roster mengalahkan pola tetap**; tanpa roster
  dipakai pola TETAP aktif (seed: Senin–Jumat 08:00–17:00, toleransi 0 —
  perilaku lama persis). Status **Terlambat tidak lagi hardcode 08:00**:
  terlambat bila check-in melewati jam masuk jadwal + toleransi. Di luar
  hari kerja pola tetap, check-in tetap dicatat dan diberi keterangan
  "Di luar hari kerja (pola tetap)". Check-out menghitung lembur dari jam
  keluar jadwal, termasuk shift lintas tengah malam (menutup baris
  kemarin). Setiap baris absensi menyimpan **snapshot jadwal** (nama pola
  + jam masuk/keluar) — perubahan pola tidak mengubah riwayat. Seed
  menambah 3 shift contoh (Pagi 07:00–15:00, Siang 15:00–23:00, Malam
  23:00–07:00 lintas hari) + roster contoh. Pengelolaan di section
  "Jam Kerja — Tetap & Shift" pada halaman Absensi (Admin HR & Manajer).
- **Dokumen pendukung & upload standar HR (migrasi 005).** Sebelumnya
  fitur ini **belum ada sama sekali**; kini ada tabel `dokumen` +
  unggah/daftar/unduh untuk tiga pemilik: **karyawan** (kategori KTP,
  KK, NPWP, Ijazah, Transkrip Nilai, Foto, CV, Kontrak Kerja,
  Paklaring, Sertifikat, Lainnya), **kandidat** (CV — penanda "CV ✓"
  di papan rekrutmen), dan **cuti** (Surat Dokter/Bukti Lainnya).
  Berkas divalidasi dari **magic bytes** (PDF/JPEG/PNG; CV boleh
  DOC/DOCX), maks **5 MB** (413), tipe asing/palsu **415**, disimpan
  dengan nama UUID di folder env `UPLOAD_DIR` (ter-gitignore; volume
  compose `uploads-data`). Dokumen **diarsipkan, bukan dihapus**
  (`DELETE /dokumen/:id`, Admin HR; bisa dipulihkan). Aturan standar:
  **cuti Sakit > 1 hari tidak bisa disetujui sebelum ada lampiran**
  Surat Dokter/Bukti Lainnya. Detail: PENJELASAN_KODE.md §13.
- **Validator di SETIAP method + error tuntas.** Semua `:id` di path
  divalidasi satu pola (`parse_id`: non-numerik/nol/negatif → 400
  format tunggal, tak ada → 404); query GET tervalidasi (status ∈ enum,
  tanggal kalender sah, periode `YYYY-MM`, rentang dari ≤ sampai);
  DELETE tervalidasi peran/keberadaan/konflik (arsip ganda → 409).
  Daftar kode error kini lengkap termasuk **413 PAYLOAD_TOO_LARGE**
  dan **415 UNSUPPORTED_MEDIA_TYPE**; matriks validasi per endpoint
  ada di PENJELASAN_KODE.md §13B.
- **Perjalanan dinas (migrasi 006, perintah user 2026-11-04).**
  Sebelumnya fitur ini **belum ada sama sekali**; kini ada halaman
  **Perjalanan Dinas**: pengajuan (tujuan, keperluan, tanggal
  berangkat–kembali, biaya transport/penginapan/uang harian) dengan
  snapshot nama/divisi/jabatan dan **total dihitung server**
  (transport + penginapan + uang harian × hari inklusif; payroll
  tidak diubah). Persetujuan hanya Admin HR/Manajer (pola cuti);
  pengajuan **tidak dihapus** (`DELETE` → 405; yang salah diarahkan
  ke Ditolak). Saat **disetujui**, absensi karyawan otomatis
  berstatus **"Dinas"** untuk tanggal yang belum punya baris
  (baris lama tidak ditimpa); bila persetujuan dibatalkan, baris
  Dinas otomatis itu dibersihkan lewat penanda uniknya — kecuali
  tanggal yang masih dicakup perjalanan lain yang disetujui:
  barisnya dipertahankan dan penandanya dialihkan ke perjalanan
  penutup itu. Lampiran
  memakai sistem dokumen yang sama dengan pemilik **DINAS**
  (Surat Tugas, Bukti Transport, Bukti Penginapan, Lainnya; maks
  5 MB, magic bytes) — **tanpa** aturan blokir persetujuan. Ada
  ekspor CSV (`GET /perjalanan/ekspor`). Detail: PENJELASAN_KODE.md
  §14.

## Verifikasi (VM agent, oleh koordinator)

- **Ronde dokumen + validator semua method + error (2026-11-04):**
  `cargo test` **14/14 tes integrasi + 7/7 unit hijau di MySQL 8.0.44
  DAN di SQLite** (suite sama; tes baru: `dokumen_upload_unduh_arsip`,
  `cuti_sakit_wajib_lampiran`, `matriks_negatif`). Migrasi **005 teruji
  dari DB kosong (001→005) di kedua dialek** lewat suite, dan sebagai
  **upgrade di `karsa_db` berpenduduk** (001–005 tercatat, dokumen 0,
  seed utuh). E2E curl di MySQL: unggah KTP PDF → 200 metadata benar,
  unggah Foto PNG → 200, **PDF palsu → 415 format tunggal**, unduh →
  **checksum byte identik**, arsip → daftar menyusut, **arsip ganda →
  409**. Uji browser lokal **9/9 PASS, 0 error konsol aplikasi** (login
  → panel Dokumen di mode ubah karyawan → unggah `ktp.pdf` muncul di
  daftar → unduh terpicu & berkas tiba → unggah `.exe` ditolak pesan
  klien → unggah PDF palsu menampilkan pesan 415 server). Frontend
  `npm run build` lolos.
- **Ronde manajemen akun + jam kerja fixed/shift (2026-11-04):**
  `cargo test` **11/11 tes integrasi + 7/7 unit hijau di MySQL 8.0.44
  DAN di SQLite** (suite sama; tes baru: akun hanya dibuat Admin HR —
  `POST /api/auth/register` → 404; nonaktif memutus token & login;
  anti-lockout; reset sandi; ganti sandi sendiri; resolusi roster
  mengalahkan pola tetap; snapshot jadwal kebal perubahan pola; validasi
  CRUD shift & roster). Migrasi **003 + 004 teruji dari DB kosong
  (001→004) di kedua dialek** lewat suite, dan sebagai **upgrade di
  `karsa_db` berpenduduk**: users lama ter-backfill `aktif=1` (3/3),
  absensi lama 105/105 ter-backfill snapshot pola tetap 08:00–17:00,
  pola + shift + roster contoh terseed. E2E curl di MySQL **18/18 PASS**
  (register 404; admin buat akun Manajer → login; nonaktif → login 401
  "dinonaktifkan" + token lama 401; aktif lagi → pulih; check-in pola
  tetap & roster Shift Malam tercatat dengan snapshot masing-masing;
  ubah pola tidak mengubah snapshot lama; roster upsert mengganti
  shift). Uji browser lokal **17/17 PASS, 0 error konsol aplikasi**
  (login tanpa tautan register; menu Pengguna khusus Admin HR; buat akun
  dari UI; nonaktifkan akun demo → sesi baru login ditolak berpesan
  dinonaktifkan; section Jam Kerja tampil; toleransi 15 → check-in
  10 menit lewat tercatat **Hadir**, toleransi diturunkan ke 5 →
  check-in tercatat **Terlambat**). Frontend `npm run build` lolos
  (route `/pengguna` ter-build; tidak ada route `/register`).
- **Ronde nonaktif + dinamis + validator + snapshot (2026-11-03 sore):**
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
- Repo GitHub privat ter-push sampai migrasi 004 (`c04b406`); ronde
  dokumen/validator/error (migrasi 005) baru **commit lokal**, belum
  di-push (menunggu perintah user). Belum ada: deploy publik, lupa
  password via email (jalur pemulihan = reset sandi oleh Admin HR),
  dan ekspor selain CSV cuti.
- Dua celah penolakan bawaan Axum yang sempat tercatat di
  PENJELASAN_KODE.md §13C kini **tertutup**: route upload
  menonaktifkan `DefaultBodyLimit` framework dan handler menegakkan
  batas sendiri saat membaca multipart streaming (semua 413 kini
  format tunggal), dan semua handler GET memakai extractor
  `ValidQuery` sehingga query non-numerik (`?karyawan_id=abc`)
  menjawab 400 format tunggal — bukan lagi teks bawaan framework.
