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
│   │   ├── mysql/           # migrasi dialek MySQL: 001_init.sql, 002_snapshot.sql
│   │   └── sqlite/          # migrasi dialek SQLite: 001_init.sql, 002_snapshot.sql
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
  (tes `dashboard_dari_database` menguncinya: total **15** dari seed —
  16 karyawan seed dikurangi 1 yang berstatus Nonaktif; lihat §7).
- **Karyawan** — buat/baca/ubah + ubah status; **tidak ada hapus** (lihat §7).
  Pencarian + filter divisi/status diterapkan sebagai filter SeaORM di
  repository. Validasi penuh di lapisan Service (lihat §9).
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
- **Rekrutmen** — lowongan (bisa diubah via `PUT /lowongan/:id`) + kandidat;
  kandidat terikat `lowongan_id`, tetapi posisi pada respons adalah
  **snapshot judul lowongan saat melamar** (lihat §10). Pipeline 6 tahap:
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

## 7. Keputusan: yang berelasi tidak dihapus, dinonaktifkan

Perintah user: *"Fitur hapus yang ada relasi mending ganti jadi nonaktif."*

- Satu-satunya fitur hapus di aplikasi adalah karyawan — dan karyawan
  berelasi ke absensi, cuti, payroll, kinerja, dan (secara nama) onboarding.
  Jalur DELETE dihapus total: route kini menjawab **405 METHOD_NOT_ALLOWED**
  secara eksplisit (handler `hapus_tidak_didukung`, format error tunggal),
  handler/service/repository `delete` dibuang, `api.del` di frontend dibuang,
  tombol "Hapus" dibuang.
- Penggantinya: **`PUT /api/karyawan/:id/status`** `{status}` — pola yang
  sama dengan status cuti/payroll. Hanya **Admin HR** (peran lain 403);
  nilai sah = enum status karyawan (Aktif, Cuti, Nonaktif).
- **Semantik Nonaktif** (semua teruji):
  (a) baris karyawan & seluruh riwayatnya tidak terhapus dan tetap terbaca;
  (b) tampil di direktori dengan badge "Nonaktif" dan tersaring via filter
      status;
  (c) **tidak dihitung** dalam `total_karyawan` dashboard — total =
      karyawan berstatus bukan Nonaktif (Aktif + Cuti), dihitung
      `KaryawanRepository::count_selain_nonaktif`;
  (d) **dilewati generate payroll** (generate hanya memproses status Aktif);
  (e) **check-in ditolak 400** dengan pesan beralasan;
  (f) **pengajuan cuti baru ditolak 400** dengan pesan beralasan;
  (g) tombol **Aktifkan** memulihkan semuanya (terbukti di tes & E2E).
- Lowongan memang sudah berbasis status (Aktif/Ditutup) dan tidak punya
  hapus — diverifikasi, tidak diubah. Tidak ada DELETE lain di seluruh
  backend/frontend (grep menyeluruh).

## 8. Sapuan data dinamis — hasil audit menyeluruh

Perintah user: *"Pastikan semua data itu dinamis ya."* Audit semua halaman
frontend + backend; hasil:

**Diperbaiki (sebelumnya hardcode, sekarang dari database):**
1. **Daftar divisi** di halaman Karyawan (filter + form) — dulu konstanta
   `DIVISI` 5 nilai di kode. Sekarang **`GET /api/karyawan/divisi`** =
   distinct kolom `divisi` tabel karyawan (`KaryawanRepository::list_divisi`);
   filter memakai endpoint itu, dan form memakai **combobox/datalist**
   (pilih yang ada atau ketik baru) supaya divisi baru lahir dari data.
   Bukti uji: karyawan baru berdivisi "Logistik" → divisi itu muncul di
   endpoint dan bisa dipakai filter (tes integrasi + E2E + uji browser).
2. **Total karyawan dashboard** — dulu `count_all` (menghitung juga yang
   Nonaktif); sekarang `count_selain_nonaktif` sesuai semantik §7.

**Terbukti sudah dinamis (ditelusuri, tidak diubah):** angka & grafik
dashboard (agregat DB di Service Dashboard), daftar & rekap absensi,
daftar cuti, payroll & total bersihnya (dihitung dari baris API), ringkasan
tim kinerja (agregat dari data), lowongan & jumlah kandidat, daftar
karyawan di semua dropdown (dari `GET /karyawan`), jadwal wawancara &
onboarding (dari DB).

**Konstanta yang sah — enum domain tetap (bukan data):** status karyawan
(Aktif/Cuti/Nonaktif), status cuti (Menunggu/Disetujui/Ditolak), status
payroll (Proses/Terbayar), status absensi (Hadir/Terlambat/Izin/Alpa),
status lowongan (Aktif/Ditutup), tahap kandidat (Melamar…Ditolak), jenis
cuti pada pilihan form, peran (Admin HR/Manajer/Karyawan). Nilainya
didefinisikan satu sumber per sisi: backend di `services/validasi.rs`,
frontend di konstanta halaman masing-masing, dan divalidasi backend.
Akun demo di halaman login adalah konstanta *bantuan masuk* yang cocok
dengan seed terdokumentasi — bukan data aplikasi.

**Statis menurut sifatnya:** halaman **Referensi Desain** (daftar referensi
Behance/Dribbble + palet) — kini berlabel jelas di halamannya bahwa isinya
referensi statis, bukan data aplikasi.

## 9. Format error tunggal & validator

Perintah user: *"Handling error diperhatikan dan validator."*

**Format error tunggal** (`src/error.rs`) untuk SEMUA respons gagal —
handler, validator, extractor body, rute tak dikenal, metode salah:

```text
{ "error": { "code": "<KODE>", "message": "<pesan Bahasa Indonesia>" } }
```

Kode: `VALIDATION_ERROR` 400, `UNAUTHORIZED` 401, `FORBIDDEN` 403,
`NOT_FOUND` 404, `METHOD_NOT_ALLOWED` 405, `CONFLICT` 409,
`INTERNAL_ERROR` 500. Kesalahan database/internal **tidak dibocorkan**:
detailnya ditulis ke log server (`eprintln!`), klien menerima pesan umum.
Body JSON rusak/field hilang dipetakan extractor `ValidJson` ke 400 dalam
format yang sama (bukan teks polos bawaan Axum). Jalur panic di request
dibersihkan: `checkout` repository tidak lagi `expect(...)` — mengembalikan
`Option` yang dipetakan pemanggil ke 404; sisa `expect` hanya di jalur
startup (bind/migrasi) dan primitif kripto yang tidak gagal untuk input
sah. Frontend membaca `error.message`, menampilkannya sebagai banner/
notice per halaman (tidak gagal diam), dan **401 → sesi dibersihkan &
kembali ke /login**.

**Validator di lapisan Service** (`src/services/validasi.rs`), dipanggil
handler **sebelum** Repository untuk semua input tulis:
field wajib tidak kosong; panjang string wajar (nama ≤100, email ≤255,
telepon ≤20, alasan/catatan ≤500); **format email** valid (satu `@`,
domain bertitik, tanpa spasi); **email karyawan unik → 409 CONFLICT**
(create & update, dikecualikan diri sendiri saat update); **tanggal** ISO
valid kalender & tahun 1950–2100; **cuti: selesai ≥ mulai**; **gaji_pokok
> 0**; **skor kinerja 0–100**; **enum** tervalidasi (status
karyawan/cuti/payroll/lowongan, tahap kandidat); **periode payroll
YYYY-MM** (bulan 01–12); **relasi harus ada** — `karyawan_id` /
`lowongan_id` tak ditemukan → **404 NOT_FOUND** (pilihan yang
didokumentasikan di sini: relasi yang dirujuk tidak ada diperlakukan
sebagai sumber daya tak ditemukan, konsisten dengan GET by id).
Validasi dasar juga ada di klien (email, gaji > 0, rentang tanggal cuti)
dengan pesan inline sebelum kirim; API tetap validator utama.
Tes `validasi_dan_format_error_konsisten` mengunci semua kasus itu di
kedua backend.

## 10. Prinsip snapshot: riwayat menyimpan teks, bukan relasi hidup

Perintah user: *"Untuk data yang bisa berubah pastikan menyimpan data teks
bukan relasi karena riwayat akan ikut berubah."*

Relasi (`*_id`) tetap disimpan untuk tautan & filter, TETAPI atribut
master yang bisa berubah **disalin sebagai teks snapshot saat catatan
dibuat**, dan pembacaan riwayat memakai snapshot itu:

| Modul | Kolom snapshot (migrasi 002) | Dipakai untuk |
|---|---|---|
| Payroll | `nama_snapshot`, `divisi_snapshot`, `jabatan_snapshot` + semua komponen angka (sudah nilai salinan sejak awal) | slip & daftar payroll — **tidak dihitung ulang** dari gaji master |
| Cuti | `nama_snapshot`, `divisi_snapshot` | daftar cuti & persetujuan dashboard |
| Absensi | `nama_snapshot`, `divisi_snapshot` | rekap & linimasa absensi |
| Kinerja | `nama_snapshot`, `divisi_snapshot`, `jabatan_snapshot` | daftar penilaian & ringkasan tim (pengelompokan per divisi snapshot) |
| Kandidat | `posisi_snapshot` (judul lowongan saat melamar) | papan pipeline — judul lowongan boleh diganti tanpa mengubah riwayat lamaran |

Onboarding sejak awal menyimpan `nama` sebagai teks miliknya sendiri
(tidak berelasi ke karyawan/lowongan), jadi tidak butuh snapshot.

**Migrasi 002** (`migrations/mysql/002_snapshot.sql` &
`migrations/sqlite/002_snapshot.sql`): `ALTER TABLE … ADD COLUMN`
(nullable, baris lama aman) + **backfill** baris lama dari data master saat
migrasi berjalan (nilai awal paling masuk akal). Teruji: dari DB kosong
001→002 di kedua dialek, dan sebagai upgrade di `karsa_db` berisi data —
backfill absensi 105/105, cuti 5/5, kandidat 9/9 terisi.

**Beda snapshot vs live (pilihan per modul):** daftar *riwayat* (slip
payroll, cuti, absensi, kinerja, papan kandidat) menampilkan snapshot;
daftar *operasional master* (direktori karyawan, daftar lowongan) tetap
menampilkan data master terkini karena memang dimaksudkan live.
Pembacaan snapshot memakai fallback ke master hanya bila snapshot kosong
(baris sangat lama) — setelah backfill 002, baris seed & produksi sudah
terisi. Tes `snapshot_riwayat_tidak_berubah` membuktikan di kedua backend:
payroll dibuat → divisi + gaji master diubah → slip tetap divisi & angka
lama; cuti diajukan → karyawan pindah divisi → catatan tetap divisi saat
pengajuan; judul lowongan diubah → riwayat kandidat tetap judul lama.
