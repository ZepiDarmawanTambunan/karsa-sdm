# PENJELASAN KODE — KARSA SDM

Website manajemen SDM asli (bukan lagi prototipe) dengan desain retro space-age 70-an
sesuai prototipe yang disetujui user. Dokumen ini menjelaskan peta folder, alur data,
dan keputusan desainnya.

## 1. Tumpukan teknologi (keputusan user)

| Lapisan | Pilihan | Catatan |
|---|---|---|
| Backend | **Rust + Axum + sqlx** | User menulis "Axim" — maksudnya Axum. |
| ORM | **SeaORM** di atas sqlx | Hanya di lapisan Repository (lihat §3). |
| Frontend | **Next.js 15 (App Router, TypeScript) + zustand** | Pola yang biasa dipakai user. |
| Database | **MySQL 8** (utama, teruji 8.0.44) + **SQLite** (opsi dev cepat) | Dipilih dari skema `DATABASE_URL`; migrasi per dialek (lihat §3). MySQL di VM agent ternyata terinstal non-root di `~/mysql/` (temuan saat porting). |
| Deploy | `docker-compose.yml` (mysql + api + web) | Untuk laptop/VPS user. |

## 2. Peta folder

```
karsa-sdm/
├── backend/                    # Rust — Axum + SeaORM/sqlx
│   ├── Cargo.toml              # axum 0.7, sea-orm 1.1 (sqlx-mysql + sqlx-sqlite), sqlx 0.8, argon2, jsonwebtoken
│   ├── migrations/
│   │   ├── mysql/001_init.sql  # migrasi berversi 001 dialek MySQL (AUTO_INCREMENT, InnoDB, utf8mb4)
│   │   └── sqlite/001_init.sql # migrasi berversi 001 dialek SQLite (AUTOINCREMENT)
│   ├── src/
│   │   ├── main.rs             # titik masuk: baca env, init_app, bind :PORT (bawaan 8080)
│   │   ├── lib.rs              # AppState + perakitan router /api
│   │   ├── db.rs               # koneksi + runner migrasi berversi multi-dialek (SATU-SATUNYA pemakai sqlx langsung); memilih dialek dari skema DATABASE_URL dan memotong skrip migrasi per pernyataan agar identik di MySQL & SQLite
│   │   ├── auth.rs             # hash/verifikasi argon2 + buat/verifikasi JWT + ekstaktor peran
│   │   ├── error.rs            # error JSON seragam {error: "..."} + status HTTP
│   │   ├── models.rs           # DTO kontrak API (request/response per modul)
│   │   ├── entities/           # 9 entity SeaORM (lihat §3)
│   │   ├── repositories/       # 9 repository — satu-satunya tempat query SeaORM
│   │   ├── services/           # logika bisnis: dashboard.rs, payroll.rs, seed.rs
│   │   └── handlers/           # handler Axum per domain (tipis, tanpa query)
│   └── tests/api_tests.rs      # 6 tes integrasi; backend dipilih env KARSA_TEST_BACKEND (sqlite = file temp / mysql = database karsa_test_* unik per tes di server KARSA_TEST_MYSQL_BASE)
├── web/                        # Next.js
│   └── src/
│       ├── app/                # login, dashboard, karyawan, absensi, cuti, payroll,
│       │                       # rekrutmen, kinerja, referensi + globals.css (gaya retro)
│       ├── components/AppShell.tsx  # sidebar retro + penjaga login + banner koneksi
│       ├── lib/api.ts          # klien API (Bearer dari store, pesan error ditampilkan)
│       └── store/auth.ts       # zustand + persist localStorage "karsa-auth"
├── docker-compose.yml
├── README.md
└── PENJELASAN_KODE.md          # dokumen ini
```

## 3. ORM: relasi Axum → Service → Repository (SeaORM) → sqlx → database

Aturan yang ditetapkan user (sama seperti ketentuannya di InvenTrack untuk GORM):
**ORM hanya hidup di lapisan Repository.**

```
Request HTTP
  → Handler Axum (handlers/)        : parse JSON, cek peran dari JWT, panggil service/repository
  → Service (services/)             : aturan bisnis murni (rumus payroll, agregasi dashboard, seed)
  → Repository (repositories/)      : SATU-SATUNYA tempat SeaORM — Entity::find/insert/update,
                                      filter, dan raw query agregat dashboard (itupun di sini)
  → SeaORM → sqlx → MySQL / SQLite  : sqlx adalah fondasi driver di bawah SeaORM
                                      (driver sqlx-mysql atau sqlx-sqlite mengikuti
                                      skema DATABASE_URL); pemakaian sqlx langsung
                                      hanya ada di db.rs (runner migrasi), bukan
                                      untuk CRUD aplikasi.
```

Bukti penegakan (diverifikasi koordinator dengan grep): `src/handlers/` bersih dari
`sea_orm`/`sqlx`/`Entity::`; `src/services/` hanya menyebut tipe `DatabaseConnection`
untuk meneruskan koneksi ke repository — tidak membangun query apa pun.

**Daftar entity SeaORM (9)** — `src/entities/`, masing-masing `DeriveEntityModel`,
tanggal disimpan TEXT, gaji INTEGER (rupiah penuh, tanpa desimal):

`user` (tabel `users`), `karyawan`, `absensi`, `cuti`, `payroll`, `lowongan`,
`kandidat`, `kinerja`, `onboarding`. Tipe dipetakan agar identik di dua
dialek: tanggal/jam tetap teks ISO (`VARCHAR`/`TEXT`), gaji `BIGINT`/`INTEGER`
(i64), `lembur_jam` `DOUBLE`/`REAL` (f64) — karena itu tidak ada penyesuaian
query yang diperlukan di Repository saat pindah dialek; satu-satunya kode
sadar-dialek ada di runner migrasi `db.rs`.

**Peta repository per modul** (`src/repositories/`): `UserRepository`,
`KaryawanRepository` (list dengan filter search/divisi/status, list_aktif, hitung),
`AbsensiRepository` (termasuk agregat status per tanggal), `CutiRepository`,
`PayrollRepository`, `LowonganRepository` + `KandidatRepository` (rekrutmen.rs),
`KinerjaRepository`, `OnboardingRepository`, dan `DashboardRepository` yang
mengomposisi repository lain untuk agregat dashboard.

**Kenapa migrasi tetap berversi (dan bukan sinkronisasi otomatis dari entity):**
skema adalah kontrak yang harus bisa diaudit & direproduksi di mesin lain. Entity
SeaORM hanya memetakan tabel yang sudah ada; mengubah entity tidak boleh diam-diam
mengubah database produksi. Karena itu skema hanya berubah lewat berkas `.sql`
berversi per dialek di `migrations/mysql/` dan `migrations/sqlite/`,
didaftarkan berurutan di konstanta `MIGRATIONS_MYSQL` / `MIGRATIONS_SQLITE`
(`src/db.rs`), dijalankan sekali per pernyataan, dan dicatat di tabel
`schema_migrations (version, applied_at)`. Setiap versi migrasi wajib punya
padanan di kedua dialek. Runner bersifat idempotent.

## 4. Alur data per modul

- **Auth** — `POST /api/auth/login`: repository mencari user by email → argon2 verify
  → JWT (klaim id, nama, peran; secret dari env `JWT_SECRET`). Middleware ekstaktor
  membaca `Authorization: Bearer …`; aksi persetujuan cuti menolak peran Karyawan
  dengan **403** (terbukti di tes & E2E).
- **Dashboard** — `GET /api/dashboard`: Service Dashboard meminta agregat ke
  DashboardRepository dkk. — total karyawan, hadir hari ini (Hadir + Terlambat),
  sedang cuti, lowongan aktif, jumlah pengajuan menunggu, grafik 7 hari
  (tanggal + nama hari Indonesia), progres onboarding, daftar persetujuan menunggu,
  jadwal wawancara hari ini. **Semua angka dihitung dari DB, tidak ada hardcode**
  (tes `dashboard_dari_database` menguncinya: total 16 dari seed).
- **Karyawan** — CRUD penuh; pencarian + filter divisi/status diterapkan sebagai
  filter SeaORM di repository. Validasi: email harus berisi `@`, gaji ≥ 0,
  field wajib tidak kosong → 400 `{error}`.
- **Absensi** — check-in membuat baris hari ini (status **Terlambat** bila lewat
  08:00), check-out mengisi jam keluar; `GET /absensi/rekap` merangkum jumlah per
  status untuk Senin s.d. hari ini.
- **Cuti & Izin** — pengajuan berstatus `Menunggu`; `PUT /cuti/:id/status` oleh
  Admin HR/Manajer mengubahnya nyata di DB; `GET /cuti/export` mengunduh CSV
  (rute export didaftarkan sebelum `:id` agar tidak tertelan parameter).
- **Payroll** — `POST /payroll/generate {periode}` membuat payroll semua karyawan
  Aktif yang belum punya baris pada periode itu (generate ulang tidak duplikat).
  Rumus (di `services/payroll.rs`, **perhitungan contoh yang terdokumentasi**,
  bukan aturan pajak resmi):
  tunjangan = 10% × gaji pokok; BPJS Kesehatan = 1% × gaji pokok;
  BPJS Ketenagakerjaan = 2% × gaji pokok;
  PPh 21 = 5% × (gaji pokok + tunjangan) bila bruto > Rp5.000.000, selain itu 0;
  gaji bersih = pokok + tunjangan − BPJS Kes − BPJS TK − PPh 21.
  Contoh terverifikasi tes: pokok Rp10.000.000 → bersih **Rp10.150.000**.
  Slip gaji ditampilkan frontend sebagai modal siap cetak (formal saat print).
- **Rekrutmen** — lowongan + kandidat; kandidat terikat `lowongan_id`
  (nama posisi pada respons diturunkan dari lowongannya). Pipeline 6 tahap:
  Melamar → Screening → Wawancara → Offering → Diterima, plus Ditolak;
  `PUT /kandidat/:id/tahap` memindahkannya nyata di DB.
- **Kinerja** — penilaian per karyawan/periode/skor/catatan;
  `GET /kinerja/ringkasan-tim` = rata-rata skor per divisi (diagregasi Service
  dari data Repository).

## 5. Frontend

- Semua halaman setelah login memakai `AppShell` (sidebar cokelat tua, badge
  stempel, busur pelangi) dan ter-redirect ke `/login` bila belum ada token.
- `lib/api.ts` membaca `NEXT_PUBLIC_API_URL` (bawaan `http://localhost:8080/api`),
  melampirkan JWT, menormalkan respons list (array langsung atau `{data:[...]}`),
  dan menampilkan pesan error API ke user — termasuk banner "Tidak dapat
  terhubung ke server" bila API mati, tanpa crash.
- Gaya retro terpusat di `globals.css`: krem `#FFF6E5`, oranye bakar `#E85D26`,
  mustard `#E9B44C`, cokelat tua `#3B2314`, border tebal + hard shadow, font
  Fraunces (Google Fonts) untuk judul; `@media print` membuat slip gaji formal.
- Perbaikan hasil integrasi koordinator: (a) form tambah kandidat kini memilih
  **lowongan** (mengirim `lowongan_id` sesuai kontrak backend) — sebelumnya teks
  bebas `posisi` yang pasti ditolak backend; (b) jumlah kandidat lowongan membaca
  field backend `jumlah_kandidat`; (c) daftar divisi diselaraskan dengan seed
  (Produksi, Pemasaran, Keuangan, Teknologi, Operasional); (d) bug pencarian
  karyawan: closure `useCallback` menangkap `search` basi sehingga pencarian
  tidak pernah menyaring — diperbaiki dengan meneruskan nilai filter eksplisit,
  terbukti di uji browser (cari "siti" → tabel 1 baris); (e) favicon retro
  `src/app/icon.svg` ditambahkan (sebelumnya 404).

## 6. Cara menjalankan & verifikasi

Lihat README.md.

**Porting MySQL (2026-11-03, lanjutan):** MySQL 8.0.44 lokal (instalasi
non-root di `~/mysql/`) dinyalakan; database `karsa_db` + user aplikasi
khusus dibuat. Migrasi dari database kosong membentuk 9 tabel aplikasi +
`schema_migrations` (001_init tercatat). Suite yang sama hijau di MySQL
**6/6 integrasi + 2/2 unit** (database tes `karsa_test_*` unik per test,
dibersihkan setelahnya) dan regresi SQLite tetap **6/6 + 2/2**. E2E curl di
atas server MySQL **16/16 langkah**: login 200/401, dashboard 16/10/1/4/2,
karyawan baru, cuti 403 (Karyawan) → 200 Disetujui (Admin), CSV 200,
payroll gaji Rp8 jt → bersih **Rp8.120.000** (identik SQLite), kandidat
Melamar→Screening, kinerja, hapus data tes. Uji browser lokal di atas
backend MySQL lulus dengan 0 error konsol aplikasi. Setelah verifikasi,
`karsa_db` dikembalikan ke seed murni.

Ringkas bukti verifikasi Fase 1 (2026-11-03, oleh koordinator, di SQLite):
`cargo test` **6/6 hijau**; E2E curl 16 langkah semua status sesuai harapan
(login 200/401, buat karyawan 200, cuti 403 untuk Karyawan lalu 200 Disetujui
oleh Admin, ekspor CSV 200, check-in 200, generate payroll 200 dengan angka
sesuai rumus, kandidat Melamar→Screening 200, kinerja 200, hapus data tes 200);
`npm run build` lolos (14/14 route termasuk `/icon.svg`); uji browser headless
lokal **12/12 langkah lolos, 0 error konsol aplikasi** (login → dashboard 16
karyawan → cari "siti" 1 baris → setujui cuti → payroll tampil Rupiah →
majukan kandidat). Satu-satunya error konsol adalah Google Fonts yang terblokir
egress sandbox Chromium lokal (`ERR_TUNNEL_CONNECTION_FAILED`) — batas
lingkungan uji, bukan aplikasi; di jaringan normal font termuat, dan fallback
serif/sans tetap terbaca.
