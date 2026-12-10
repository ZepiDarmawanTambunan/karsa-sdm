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
  Aktif pada periode itu; generate ulang menghitung ulang baris yang masih
  "Proses" (baris "Terbayar" final, tidak diubah) — lihat §Payroll resmi.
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
| Absensi | `nama_snapshot`, `divisi_snapshot` (002) + `jadwal_nama_snapshot`, `jadwal_masuk_snapshot`, `jadwal_keluar_snapshot` (004, lihat §12) | rekap & linimasa absensi; status/lembur historis tidak dihitung ulang dari pola yang sudah berubah |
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

## 11. Manajemen akun: hanya Admin HR yang membuat akun (register TIDAK ada)

Keputusan user (2026-11-04): *"Register gak perlu deh — biar admin yang
buat akun nya."* Maka:

- **Tidak ada endpoint `POST /api/auth/register`, tidak ada halaman
  `/register`, dan halaman login tidak menampilkan tautan daftar.**
  Satu-satunya jalan membuat akun adalah manajemen akun oleh Admin HR.
  Tes integrasi mengunci ini: `POST /api/auth/register` → 404.
- **Migrasi 003** (`003_akun_aktif.sql`, kedua dialek): kolom
  `users.aktif` (bawaan aktif; baris lama ter-backfill aktif). Akun
  mengikuti prinsip yang sama seperti karyawan: yang berelasi
  **dinonaktifkan, bukan dihapus** — tidak ada endpoint DELETE user.
- **Endpoint** (`handlers/pengguna.rs`, semua khusus Admin HR — peran
  lain 403; `handlers/auth.rs` untuk login & sandi sendiri):

  | Method & path | Fungsi |
  |---|---|
  | `GET /api/pengguna` | daftar akun + nama karyawan tertaut + status aktif |
  | `POST /api/pengguna` | buat akun: nama, email unik (409), sandi awal min. 8, peran (enum), `karyawan_id` opsional (tak ada → 404; sudah tertaut ke akun lain → 409) |
  | `PUT /api/pengguna/:id` | ubah nama/email/peran/tautan (lepas tautan = `karyawan_id: null`) |
  | `PUT /api/pengguna/:id/sandi` | reset sandi oleh Admin — **jalur pemulihan resmi** karena email pemulihan belum tersambung |
  | `PUT /api/pengguna/:id/status` | aktif/nonaktifkan akun |
  | `PUT /api/auth/sandi` | user login mengganti sandinya sendiri (sandi lama diverifikasi → 401 bila salah; baru min. 8 & harus beda → 400) |

  `password_hash` tidak pernah keluar: semua respons memakai DTO
  `PenggunaResponse` (`models.rs`) yang memang tidak punya field itu.
  Semua input lewat validator terpusat (`validasi_akun`,
  `validasi_sandi`, `validasi_peran` di `services/validasi.rs`).
- **Token akun nonaktif langsung mati.** Ekstraktor `AuthUser`
  (`src/auth.rs`) tidak lagi percaya klaim JWT semata: setiap request,
  user dibaca ulang dari database lewat `UserRepository` — tidak
  ditemukan atau `aktif = false` → 401. Identitas (nama/peran) juga
  dibaca segar dari DB, jadi perubahan peran langsung berlaku.
- **Login akun nonaktif** menjawab 401 berpesan "…dinonaktifkan…",
  tetapi pesan khusus itu hanya muncul **setelah** password terbukti
  benar; email tak terdaftar vs sandi salah tetap satu pesan generik
  "email atau password salah" (tidak membocorkan keberadaan akun).
- **Pengaman anti-lockout** (di handler pengguna): Admin tidak bisa
  menonaktifkan akunnya sendiri (400), dan Admin HR **aktif terakhir**
  tidak bisa dinonaktifkan maupun diturunkan perannya (400) — dihitung
  lewat `UserRepository::count_admin_aktif`.
- **Frontend:** halaman `/pengguna` — kartu "Kata Sandi Saya" untuk
  semua peran yang login; daftar & form akun hanya dirender untuk Admin
  HR dan menu sidebar-nya pun hanya muncul untuk peran itu
  (`AppShell.tsx`). Backend tetap penegak sebenarnya.

## 12. Jam kerja: pola TETAP (fixed) & SHIFT + roster (migrasi 004)

Perintah user: *"Khusus fitur absen pastikan bisa menerapkan fixed
working hours dan shift working hours."*

**Model data** (`004_jam_kerja.sql`, kedua dialek):

- `jam_kerja`: `nama` (unik), `tipe` (`TETAP`/`SHIFT`), `jam_masuk` &
  `jam_keluar` (teks `HH:MM`), `lintas_hari` (shift malam menyeberang
  tengah malam), `toleransi_menit`, `hari_kerja` (daftar hari `1..7`,
  hanya bermakna untuk TETAP), `aktif`. Pola yang sudah berelasi ke
  roster/riwayat **tidak dihapus — dinonaktifkan** (prinsip user).
- `roster`: `karyawan_id`, `tanggal`, `jam_kerja_id`; **unik
  (karyawan, tanggal)**. Roster adalah jadwal ke depan, jadi boleh
  diubah/dihapus; memasang ulang pasangan yang sama = **upsert**
  (shift-nya diganti) — terdokumentasi di `repositories/roster.rs`.
- `absensi` bertambah kolom snapshot jadwal (lihat §10) + `keterangan`.
  Backfill migrasi: baris lama dianggap pola tetap 08:00–17:00.

**Resolusi jadwal** (`services/jadwal.rs` — fungsi murni dari
(karyawan, tanggal, jam), teruji unit tanpa jam dinding):

1. Ada roster untuk karyawan+tanggal → pakai shift itu (mengalahkan
   pola tetap). Roster yang sudah terpasang tetap dihormati walau
   polanya kemudian dinonaktifkan; pola nonaktif hanya ditolak untuk
   pemasangan roster **baru**.
2. Selain itu → pola `TETAP` yang aktif. Bila hari itu **bukan** hari
   kerja pola tetap: check-in tetap dicatat, ditandai
   `di_luar_hari_kerja` dan berketerangan "Di luar hari kerja
   (pola tetap)" (perlakuan paling sederhana & konsisten: kehadiran
   nyata tidak ditolak, tapi terlihat jelas di rekap).
3. Bila DB belum punya pola sama sekali → bawaan terbangun
   Senin–Jumat 08:00–17:00 toleransi 0 (jaring pengaman).

**Terlambat & lembur:** terlambat bila jam check-in > jam masuk jadwal
+ toleransi — **tidak ada lagi hardcode 08:00**. Lembur saat check-out =
menit setelah jam keluar jadwal (jam desimal, mengikuti `lembur_jam`),
dihitung dari **snapshot jadwal baris itu sendiri**; untuk shift lintas
hari, check-out keesokan paginya menutup baris kemarin (dicari dari
absensi terbuka tanggal hari ini **atau kemarin** yang jadwalnya lintas
hari). Seed pola tetap = Senin–Jumat 08:00–17:00 toleransi 0, jadi
perilaku lama (telat lewat 08:00) tidak berubah untuk data lama.

**Seed** (`services/seed.rs::seed_jam_kerja`, idempotent dan dipanggil
terpisah dari seed utama agar DB lama yang ter-upgrade pun mendapat
pola): pola tetap bawaan + Shift Pagi 07:00–15:00, Siang 15:00–23:00,
Malam 23:00–07:00 (lintas hari) + roster contoh hari ini & besok untuk
tiga karyawan seed. Absensi historis seed ditulis dengan snapshot
jadwal pola tetap.

**Endpoint** (`handlers/jam_kerja.rs`): `GET /api/jam-kerja` (semua
peran login), `POST /api/jam-kerja`, `PUT /api/jam-kerja/:id`,
`PUT /api/jam-kerja/:id/status`, `GET /api/roster`, `POST /api/roster`,
`DELETE /api/roster/:id` — semua penulisan khusus Admin HR & Manajer
(Karyawan 403). Validasi terpusat: format `HH:MM` ketat, jam masuk ≠
keluar (400), toleransi 0–120, nama pola duplikat 409, roster ke
karyawan/pola tak ada 404, roster memakai pola non-SHIFT 400.

**Frontend:** section "Jam Kerja — Tetap & Shift" di halaman Absensi —
tabel pola (ubah/tambah/nonaktifkan), form pasang roster + daftar
roster + hapus jadwal, dan kolom **Jadwal (snapshot)** & **Keterangan**
baru di Rekap Absensi. Pengelolaan hanya dirender untuk Admin HR &
Manajer; daftar pola/roster tetap dinamis dari API untuk semua peran.

## 13. Dokumen pendukung & upload, validator semua method, error (migrasi 005)

Tiga perintah user: (A) *"Cek seperti dokumen pendukung dan yang perlu
diupload apakah sudah diterapkan atau belum. Tambahkan sesuai standar"*
— hasil audit: fitur dokumen/upload **belum ada sama sekali** (tidak ada
multipart/FormData/input file di backend maupun frontend), jadi dibangun
baru penuh. (B) *"Pastikan di setiap post put delete bahkan get memiliki
validator"*. (C) *"Dan handling error yang tepat"*.

### A. Dokumen pendukung (standar HR)

**Model** (`005_dokumen.sql`, kedua dialek): tabel `dokumen` —
`pemilik_tipe` (`KARYAWAN`/`KANDIDAT`/`CUTI`), `pemilik_id`, `kategori`,
`nama_asli`, `nama_simpan` (**UUID + ekstensi kanonik dari isi berkas** —
nama asli tidak pernah menjadi path, anti path-traversal), `mime`,
`ukuran` (byte), `diupload_oleh_id` + `pengunggah_snapshot` (nama
pengunggah sebagai teks, prinsip snapshot §10), `aktif` (arsip),
`dibuat_pada`; indeks `(pemilik_tipe, pemilik_id)`. Entity/repository/
handler: `entities/dokumen.rs`, `repositories/dokumen.rs`,
`handlers/dokumen.rs` (SeaORM tetap hanya di Repository).

**Kategori standar** (enum satu sumber di `services/validasi.rs`):
karyawan — KTP, KK, NPWP, Ijazah, Transkrip Nilai, Foto, CV, Kontrak
Kerja, Paklaring, Sertifikat, Lainnya; kandidat — CV, Lainnya;
cuti — Surat Dokter, Bukti Lainnya.

**Endpoint** (semua ber-auth; daftar hanya mengembalikan dokumen aktif
dan **tanpa** nama_simpan/path fisik):

| Endpoint | Peran | Catatan |
|---|---|---|
| `POST /api/karyawan/:id/dokumen` | Admin HR, Manajer | multipart: field teks `kategori` + file `file` |
| `POST /api/kandidat/:id/dokumen` | Admin HR, Manajer | CV boleh DOC/DOCX selain PDF/JPG/PNG |
| `POST /api/cuti/:id/dokumen` | semua peran login | lampiran pengajuan |
| `GET /api/{karyawan,kandidat,cuti}/:id/dokumen` | login; cuti: Admin HR/Manajer/pemilik cuti tertaut | pemilik tak ada → 404 |
| `GET /api/dokumen/:id/unduh` | Admin HR/Manajer selalu; Karyawan hanya dokumennya/pengajuannya sendiri | byte asli, Content-Type dari metadata, Content-Disposition nama asli |
| `DELETE /api/dokumen/:id` | Admin HR | **arsip** (`aktif=false`), bukan hapus — berkas & metadata tetap; sudah arsip → 409 |
| `PUT /api/dokumen/:id/pulihkan` | Admin HR | batalkan arsip; sudah aktif → 409 |

Dokumen terarsip hanya terlihat/dapat diunduh Admin HR (peran lain 404,
agar keberadaannya tidak bocor).

**Penyimpanan:** folder env `UPLOAD_DIR` (bawaan `backend/uploads/`),
dibuat otomatis saat startup, masuk `.gitignore` (`uploads/`), dan di
compose menjadi volume `uploads-data:/app/uploads` untuk layanan `api`.

**Validasi berkas** (di service/handler sebelum simpan, format error
tunggal): file wajib ada & tidak kosong (400); kategori harus sah untuk
pemiliknya (400); pemilik harus ada (404); ukuran maks **5 MB → 413
PAYLOAD_TOO_LARGE** (route upload menonaktifkan `DefaultBodyLimit`
framework — batas ditegakkan handler saat membaca multipart secara
streaming per chunk: berkas berhenti dibaca begitu melewati 5 MB dan
total body berhenti begitu melewati 25 MB, keduanya → 413 format
tunggal; lihat §13C);
tipe dibuktikan dari **magic bytes isi** — PDF `%PDF`, JPEG `FF D8 FF`,
PNG `89 50 4E 47`, DOC `D0 CF 11 E0`, DOCX/ZIP `PK` — ekstensi `.pdf`
berisi teks → **415 UNSUPPORTED_MEDIA_TYPE**; DOC/DOCX untuk karyawan →
415. Kegagalan IO simpan → 500 generik (detail di log).

**Aturan standar cuti sakit:** pengajuan jenis Sakit (termasuk "Izin
Sakit") berdurasi inklusif **> 1 hari tidak dapat disetujui**
(`PUT /api/cuti/:id/status` → Disetujui) sebelum ada lampiran aktif
berkategori Surat Dokter/Bukti Lainnya — ditolak **400** dengan pesan
beralasan. Pengajuan tetap boleh dibuat dulu; lampiran menyusul.
Frontend menandainya dengan lencana "Belum ada Surat Dokter — belum bisa
disetujui" pada pengajuan Sakit > 1 hari yang masih Menunggu.

**Frontend:** komponen `web/src/components/DokumenPanel.tsx` dipakai di
tiga halaman — panel Dokumen pada mode ubah Karyawan; tombol Dokumen/CV
+ penanda "CV ✓ / Belum ada CV" per kandidat di Rekrutmen; kolom
Lampiran + panel per pengajuan di Cuti. `lib/api.ts` bertambah
`upload()` (FormData, hanya header Authorization) & `unduh()` (blob →
unduhan browser); validasi klien (ekstensi per pemilik & ≤ 5 MB) sebelum
kirim, API tetap penegak utama; pesan 413/415 dari server tampil apa
adanya.

### B. Matriks validasi per endpoint (semua method)

Pola id path **satu untuk semua**: handler menerima `Path<String>` dan
memanggil `validasi::parse_id` — id non-numerik/nol/negatif → **400**
(bukan teks bawaan Axum), id sah tapi tak ada → **404**.

| Kelompok endpoint | Body (POST/PUT) | Path | Query (GET) | Peran |
|---|---|---|---|---|
| `POST /auth/login` | email format + sandi wajib | — | — | publik |
| `PUT /auth/sandi` | sandi lama wajib (401 bila salah), baru min. 8 & berbeda | — | — | login |
| `/pengguna` POST/PUT/`/:id/sandi`/`/:id/status` | `validasi_pengguna`: nama, email unik (409), peran ∈ enum, sandi min. 8, tautan karyawan ada (404) & belum tertaut (409) | `parse_id` | — | Admin HR (403) |
| `GET /pengguna` | — | — | (tanpa param) | Admin HR |
| `/karyawan` POST/PUT | `validasi_karyawan` lengkap | `parse_id` | `status` ∈ enum (400 bila ngawur); `search`/`divisi` bebas | login; status hanya Admin HR |
| `DELETE /karyawan/:id` | — | `parse_id` | — | selalu **405** (by design) |
| `/absensi` GET | — | — | `tanggal` kalender sah (400) | login |
| `POST /absensi/checkin` & `/checkout` | `karyawan_id` > 0; karyawan ada (404); Nonaktif ditolak (400) | — | — | login |
| `GET /absensi/rekap` | — | — | rentang tanggal sah & dari ≤ sampai | login |
| `/jam-kerja` POST/PUT/`/:id/status` | `HH:MM` ketat, masuk ≠ keluar, toleransi 0–120, nama unik (409) | `parse_id` | (tanpa param) | tulis: Admin HR & Manajer |
| `/roster` POST, `DELETE /roster/:id` | karyawan & pola ada (404), pola harus SHIFT aktif | `parse_id`; tak ada → 404 | `dari`/`sampai` sah & dari ≤ sampai | tulis: Admin HR & Manajer |
| `/cuti` POST | `validasi_cuti`: karyawan ada (404), selesai ≥ mulai, jenis sah | — | `status` ∈ enum | login |
| `PUT /cuti/:id/status` | status ∈ enum; **aturan lampiran Sakit > 1 hari** | `parse_id` | — | Admin HR & Manajer |
| `GET /cuti/export` | — | — | mengikuti filter daftar | Admin HR & Manajer |
| `/payroll` GET, `POST /generate`, `PUT /:id/status` | periode `YYYY-MM`; status ∈ enum | `parse_id` | `periode` `YYYY-MM` | login |
| `/lowongan` POST/PUT | `validasi_lowongan` | `parse_id` | — | login |
| `/kandidat` POST, `PUT /:id/tahap` | lowongan ada (404); tahap ∈ enum | `parse_id` | `lowongan_id` > 0 | login |
| `/kinerja` POST/GET | karyawan ada (404), skor 0–100, periode | — | `periode` `YYYY-MM` | login |
| Dokumen (§A) | multipart: kategori per pemilik, file & magic bytes, ≤ 5 MB | `parse_id`; pemilik/dokumen tak ada → 404 | — | per tabel §A; arsip/pulih Admin HR; arsip ganda → 409 |

Catatan jujur — param yang **tidak ada tidak diada-adakan**: daftar
pengguna tidak punya param `peran`, daftar kandidat tidak punya param
`tahap`, daftar pola jam-kerja tanpa query.

### C. Kode error lengkap & jaminan format

Satu-satunya bentuk respons gagal di seluruh API:
`{"error":{"code":"...","message":"..."}}` —

| HTTP | code | Arti |
|---|---|---|
| 400 | `VALIDATION_ERROR` | input/body/path/query/multipart tidak sah |
| 401 | `UNAUTHORIZED` | token tidak ada/tidak valid/akun nonaktif/sandi lama salah |
| 403 | `FORBIDDEN` | peran tidak berhak |
| 404 | `NOT_FOUND` | sumber daya/relasi/alamat API tidak ditemukan |
| 405 | `METHOD_NOT_ALLOWED` | metode tidak didukung (mis. DELETE karyawan) |
| 409 | `CONFLICT` | duplikat unik / status konflik (sudah arsip, dsb.) |
| 413 | `PAYLOAD_TOO_LARGE` | berkas > 5 MB |
| 415 | `UNSUPPORTED_MEDIA_TYPE` | tipe berkas tak dikenal/tak diizinkan (magic bytes) |
| 500 | `INTERNAL_ERROR` | kesalahan server — pesan generik; detail (DbErr/SQL/IO) **hanya di log server** |

Audit jalur request: `unwrap`/`expect`/`panic!` tidak ada di
handlers/repositories; di services hanya di kode `#[cfg(test)]`; sisanya
murni startup & primitif kripto infallible. Test `matriks_negatif`
mengunci format untuk kasus tiap method dan menegaskan respons
400/404 bebas substring `DbErr`/`sqlx`/`SELECT`/nama dialek.

**Dua celah penolakan bawaan framework — TERTUTUP (ronde lanjutan):**
(1) *Upload besar.* Dulu route upload dilapisi `DefaultBodyLimit` 6 MB,
sehingga body yang lebih besar dipotong framework lebih dulu dan bisa
menjawab 413 teks bawaan sebelum handler berjalan. Sekarang ketiga
route upload memakai `DefaultBodyLimit::disable()` (route lain tidak
berubah) dan handler `dokumen::unggah` membaca multipart **secara
streaming per chunk dengan akumulasi terbatas**: berkas yang melewati
5 MB berhenti dibaca di tengah jalan → **413 `PAYLOAD_TOO_LARGE`
format tunggal**; total body yang melewati 25 MB juga berhenti dibaca
→ 413 yang sama — memori tidak pernah menampung body tanpa batas.
(2) *Query non-numerik.* Dulu parameter query bertipe angka
(`?karyawan_id=abc`, `?lowongan_id=abc`) ditolak deserialisasi `Query`
bawaan Axum berupa teks polos. Sekarang semua handler GET
ber-parameter memakai extractor **`ValidQuery`** (`src/error.rs`,
pasangan `ValidJson` untuk query): penolakan deserialisasi — nilai
non-numerik maupun query string rusak — dipetakan ke **400
`VALIDATION_ERROR` format tunggal**. Test
`celah_format_error_upload_besar_dan_query_non_numerik` mengunci
keduanya di kedua backend (unggah 7 MB → 413 JSON tunggal;
`?karyawan_id=abc` → 400 JSON tunggal; regresi unggah sah & query sah
tetap 200).

## 14. Perjalanan dinas (migrasi 006)

Fitur yang sebelumnya **belum ada sama sekali** (nol hasil pencarian
"perjalanan/dinas/SPPD" di seluruh kode pada audit 2026-11-04),
dibangun atas perintah user di hari yang sama, mengikuti pola cuti &
dokumen yang sudah ada persis.

### A. Model & biaya

Tabel `perjalanan_dinas` (migrasi **006**, dua dialek): karyawan_id,
tujuan, keperluan, tanggal_berangkat, tanggal_kembali,
biaya_transport, biaya_penginapan, uang_harian, total_biaya, status
(`Menunggu`/`Disetujui`/`Ditolak`), snapshot teks **nama/divisi/
jabatan** karyawan saat pengajuan dibuat (prinsip §10 — riwayat tidak
membaca relasi hidup), dibuat_pada.

- `total_biaya` **dihitung server** (`services/perjalanan.rs`):
  transport + penginapan + uang_harian × jumlah hari **inklusif**
  (berangkat s/d kembali). Klien tidak mengirim total; pratinjau di
  form web memakai rumus yang sama dan hanya kosmetik. Penghitungan
  memakai aritmetika i128 yang dijepit ke i64 — input ekstrem tidak
  bisa overflow. Uang harian **hanya tercatat di pengajuan** —
  payroll TIDAK diubah fitur ini.
- Pengajuan **tidak dihapus**: tidak ada DELETE yang menghapus baris;
  `DELETE /perjalanan/:id` menjawab **405** format tunggal (pola
  karyawan), pengajuan yang salah diarahkan ke status Ditolak.

### B. Endpoint & validasi

| Endpoint | Aturan |
|---|---|
| `GET /perjalanan` | query tervalidasi: `status` ∈ enum perjalanan; `dari`/`sampai` tanggal kalender sah & `sampai >= dari`; `karyawan_id` positif (non-numerik → 400 lewat `ValidQuery`) |
| `GET /perjalanan/:id` | `parse_id` → 400; tak ada → 404 |
| `POST /perjalanan` | `validasi_perjalanan`: tujuan wajib ≤ 150, keperluan wajib ≤ 500, kedua tanggal sah & kembali ≥ berangkat, semua biaya ≥ 0; karyawan tak ada → 404; karyawan Nonaktif → 400 (pola cuti) |
| `PUT /perjalanan/:id/status` | hanya **Admin HR / Manajer** (403 untuk Karyawan — pola persetujuan cuti); status ∈ enum |
| `GET /perjalanan/ekspor` | CSV (didaftarkan sebelum `/:id`): id, karyawan, snapshot divisi/jabatan, tujuan, keperluan, tanggal, jumlah hari, tiga komponen biaya, total, status |
| `GET/POST /perjalanan/:id/dokumen` | dokumen pemilik **DINAS** (§C) |

Handler tetap bersih dari sea_orm/sqlx (terverifikasi grep); semua
query di `repositories/perjalanan.rs`, logika biaya & absensi di
`services/perjalanan.rs`, validator terpusat di
`services/validasi.rs` (`STATUS_PERJALANAN`, `validasi_perjalanan`,
`validasi_status_perjalanan`). Semua kegagalan memakai format error
tunggal §9/§13C tanpa bocor internal.

### C. Dokumen pendukung: pemilik DINAS

Sistem dokumen migrasi 005 diperluas dengan pemilik baru **DINAS**
(satu sumber di `validasi.rs`): kategori **Surat Tugas, Bukti
Transport, Bukti Penginapan, Lainnya**; aturan tipe berkas & batas
5 MB sama seperti CUTI (PDF/JPEG/PNG dari magic bytes; DOCX → 415).
Akses mengikuti pola lampiran cuti: unggah boleh peran login mana
pun; daftar/unduh untuk Admin HR & Manajer, atau user yang akunnya
tertaut ke karyawan pemilik pengajuan. **TIDAK ada aturan blokir
persetujuan** untuk dinas — beda dengan cuti sakit > 1 hari (§13A);
pengajuan tanpa lampiran tetap boleh disetujui (terkunci di test).
Frontend menampilkan jumlah lampiran per pengajuan dan panel dokumen
yang sama (`DokumenPanel` dengan `pemilikTipe="DINAS"`; segmen path
DINAS dipetakan ke `/perjalanan` di `pathDokumen`).

### D. Integrasi absensi: status "Dinas"

- Saat pengajuan menjadi **Disetujui** (`services/perjalanan.rs ::
  sinkronkan_absensi_dinas`), untuk setiap tanggal dalam rentang
  berangkat–kembali yang **belum punya baris absensi** dibuat baris
  berstatus **"Dinas"** dengan snapshot nama/divisi dari pengajuan,
  tanpa jam masuk/keluar, dan keterangan penanda unik
  **`Perjalanan dinas #<id>`**. Baris yang sudah ada (check-in, seed,
  perjalanan lain) **tidak pernah ditimpa** — teruji untuk baris seed
  pada hari yang sama dan untuk dua persetujuan yang tumpang tindih.
- Saat status berubah **dari Disetujui ke status lain**, baris
  "Dinas" otomatis milik pengajuan itu **dibersihkan** per baris
  lewat penandanya (baris teridentifikasi lewat status Dinas +
  keterangan = penanda + jam masuk NULL — baris buatan manusia
  tidak bisa tersentuh), **dengan satu pengecualian aman**: tanggal
  yang masih dicakup perjalanan **lain yang Disetujui** untuk
  karyawan yang sama barisnya **dipertahankan** dan penandanya
  **dialihkan** ke perjalanan penutup itu — jadi tidak ada tanggal
  yang kehilangan status Dinas-nya selagi masih ada persetujuan
  yang mencakupnya, dan pembersihan perjalanan penutup nantinya
  tetap menemukan baris itu. Menyetujui kembali membuat ulang
  baris yang hilang; kedua arah idempotent (terkunci di test
  integrasi, termasuk kasus dua persetujuan tumpang tindih yang
  salah satunya dibatalkan).
- **Rekap absensi** kini memuat status "Dinas" di daftar statusnya;
  **grafik dashboard** menghitung kolom `dinas` per hari (field baru
  `GrafikItem.dinas`, bar ketiga 🟦 di kartu grafik) tanpa mengubah
  arti Hadir/Terlambat/Izin. Chip "Dinas" punya warna sendiri di
  halaman Absensi.

### E. Frontend

Halaman `web/src/app/perjalanan` (menu "Perjalanan Dinas" 🧳 di
AppShell, gaya retro yang sama): filter status; form pengajuan
dengan karyawan dari endpoint dinamis `/karyawan`, tiga komponen
biaya dan pratinjau total otomatis; tabel dengan rincian biaya,
total, chip status, jumlah lampiran + panel dokumen; tombol
Setujui/Tolak mengikuti pola halaman Cuti (kolom Aksi disembunyikan
untuk peran Karyawan; backend penegak sebenarnya; tombol Tolak tetap
aktif pada baris Disetujui agar pembatalan persetujuan — dan
pembersihan absensinya — dapat dilakukan dari UI); ekspor CSV.

### F. Verifikasi ronde ini (2026-11-04)

- `cargo test`: **unit 10/10** (3 baru untuk rumus biaya/hari/
  penanda) dan **integrasi 17/17** (2 test baru:
  `perjalanan_dinas_alur_dan_absensi`,
  `perjalanan_dinas_validasi_dan_dokumen`) — hijau di **SQLite DAN
  MySQL 8.0.44** (database `karsa_test_%` sekali pakai, dibersihkan
  sesudahnya).
- Migrasi 006: dari **DB kosong** (MySQL: 001–006 terpasang + seed)
  dan **upgrade DB berpenduduk** — MySQL `karsa_db` 001–005 → 006
  dengan data utuh (3 user/16 karyawan/105 absensi), SQLite
  berpenduduk 001–005 → 006 dengan baris lama utuh.
- **E2E curl MySQL 21/21**: buat karyawan → pengajuan (total server
  Rp1.450.000) → setujui → 3 baris absensi Dinas → unggah Surat
  Tugas → unduh checksum MD5 identik → ekspor CSV memuat barisnya →
  negatif (tanggal terbalik 400, biaya negatif 400, karyawan tak ada
  404, id non-numerik 400 format tunggal, DELETE 405) → ubah ke
  Ditolak → baris Dinas bersih (0).
- **Uji browser** (Chromium headless lokal, pola §6): login → menu →
  buat pengajuan lewat form (pratinjau Rp900.000/2 hari terbukti) →
  Setujui → panel dokumen → Surat Tugas terunggah & jumlah lampiran
  menjadi 1 → absensi Dinas terverifikasi via API. Seluruh langkah
  fungsional PASS; satu-satunya error konsol adalah stylesheet
  Google Fonts yang gagal dimuat lewat tunnel proxy VM
  (`ERR_TUNNEL_CONNECTION_FAILED`) — artefak lingkungan pada semua
  halaman, bukan error aplikasi (0 pageerror, 0 kegagalan API).
- `next build` lolos (rute `/perjalanan` terdaftar); keadaan akhir:
  `karsa_db` seed murni bermigrasi 001–006, folder uploads kosong,
  semua server dimatikan.

## 15. Pengembangan Indonesia: parameter, payroll resmi, lembur, kalender & cuti, kontrak, persetujuan berjenjang (migrasi 007–012)

Ronde ini menerapkan dokumen `RANCANGAN_KARSA_INDONESIA.md` (Bab
3–7 & 11) secara penuh. Pola arsitektur tidak berubah: Handler →
Service → Repository (SeaORM hanya di Repository) → sqlx; migrasi
berversi eksplisit per dialek (MySQL + SQLite), tanpa auto-sync.

### A. Pengaturan Parameter (migrasi 007)

- Tabel `parameter_sistem` adalah **deret versi**: satu baris per
  (kunci, berlaku_mulai). `PUT /parameter/:kunci` (Admin HR saja)
  membuat baris versi BARU — tidak pernah menimpa — lengkap dengan
  `diubah_oleh_id` + snapshot nama pengubah dan `alasan` wajib.
  Validasi: nilai harus numerik untuk satuan angka dan di dalam
  rentang `min_sah..maks_sah` bawaan kunci; kunci JKK kelas harus
  bulat 1–5. `GET /parameter` mengembalikan versi yang sedang
  berlaku per kunci + penanda `menyimpang_regulasi` (nilai aktif ≠
  `nilai_regulasi`); `GET /parameter/riwayat?kunci=` (kunci opsional)
  seluruh riwayat; `GET /parameter/referensi` tabel pajak.
- 32 kunci bawaan di-seed dari kode (`services/seed_referensi.rs`,
  idempoten) dengan `berlaku_mulai = 2024-01-01` — termasuk plafon
  JP **11.086.300** sebagai nilai perusahaan saat ini (angka
  terkonfirmasi berlaku 1 Maret 2026; dicatat apa adanya agar
  periode lama tetap terhitung dengan parameter yang sama).
- Perhitungan membaca versi yang berlaku pada **tanggal periode**
  (`services/parameter.rs::baris_efektif`) — mengubah parameter hari
  ini tidak mengubah perhitungan periode lampau yang sudah
  tersimpan, dan generate periode lampau memakai versi zamannya.
- Tabel referensi sebagai DATA: `ref_ptkp` (8 status → nilai PTKP +
  kategori TER), `ref_tarif_pasal17` (5 lapisan), `ref_tarif_ter`
  (125 lapisan: A 44, B 40, C 41). Tabel TER di-encode dari
  transkripsi publik Lampiran PP 58/2023 dan **terverifikasi silang
  100% terhadap 13 lapisan jangkar** yang terdokumentasi di dokumen
  rancangan + `REFERENSI_ANGKA_REGULASI.md` (mis. A 7.500.001–
  8.550.000 → 1,5%; B 16.400.001–18.450.000 → 7%). Kejujuran:
  lampiran tidak dibaca dari PDF resmi pajak.go.id secara langsung;
  verifikasi konsultan pajak tetap wajib sebelum produksi.

### B. Payroll resmi (migrasi 008)

- `services/payroll.rs` berisi mesin murni `hitung_payroll_bulanan`
  (tanpa IO, ter-unit-test dengan kriteria dokumen) + orkestrasi
  `generate_payroll` dua fase (hitung semua baris dulu, simpan
  sesudahnya — satu karyawan gagal tidak menggugurkan yang lain...
  sebaliknya: kegagalan hitung membatalkan seluruh generate sebelum
  ada baris tersimpan).
- Definisi komponen di `komponen_gaji` (jenis PENGHASILAN/POTONGAN;
  basis NOMINAL/PERSEN_POKOK/PERSEN_BRUTO/MANUAL/OTOMATIS; penanda
  kena_pajak/masuk_dasar_bpjs/tetap) dan penugasan per karyawan di
  `karyawan_komponen` (override persen/nominal; upsert per pasangan).
  Definisi & penugasan **dinonaktifkan, bukan dihapus** (DELETE 405).
- Rumus (Bab 4): dasar BPJS = pokok + komponen tetap berpenanda
  dasar_bpjs, terplafon per program (Kes 12 jt parameter; JP plafon
  parameter; JHT/JKK/JKM tanpa plafon). **Bruto pajak** = pokok +
  penghasilan kena pajak + premi **JKK + JKM perusahaan saja**.
  Keputusan terdokumentasi: premi BPJS Kesehatan perusahaan TIDAK
  menjadi penghasilan di sini, karena kedua contoh dokumen
  (bruto 8.067.200 & 16.638.600) hanya memuat JKK/JKM dan kutipan
  Pasal 5 ayat (3) PMK 168/2023 di file referensi hanya menyebut
  keduanya — ditandai untuk verifikasi konsultan pajak.
- PPh bulanan = TER(kategori dari status PTKP) × bruto. Bulan
  terakhir (Desember, atau `paksa_bulan_terakhir`): rekonsiliasi
  tahunan — bruto setahun dari baris tersimpan tahun itu, biaya
  jabatan 5% terplafon tahunan, pengurang JHT+JP karyawan, PTKP,
  Pasal 17 progresif, PKP dibulatkan ke bawah ke ribuan; PPh bulan
  terakhir = tahunan − terbayar Jan–Nov (lantai 0). Keterbatasan
  jujur: baris payroll pra-008 (rumus contoh lama, bruto_pajak 0)
  tidak ikut direkonsiliasi secara bermakna.
- Setiap baris menyimpan `payroll_detail` (PENGHASILAN/POTONGAN/
  BEBAN_PERUSAHAAN/INFO) + snapshot `versi_parameter` (JSON nilai
  parameter terpakai) + status PTKP/kategori/tarif TER snapshot.
  Kolom agregat lama (tunjangan, bpjs_kesehatan,
  bpjs_ketenagakerjaan, pph21, gaji_bersih) tetap diisi dari rincian
  agar halaman & ekspor lama tetap berjalan. Slip gaji =
  `GET /payroll/:id` + halaman `/payroll/[id]` (cetak
  `window.print`, CSS print lokal). Ekspor CSV: `/payroll/ekspor`
  (register), `/payroll/ekspor-pph`, `/payroll/ekspor-bpjs`.
- Generate ULANG menghitung ulang baris yang masih berstatus
  **Proses** per (karyawan, periode) — id baris dipertahankan,
  rincian snapshot diganti hasil hitung terbaru — agar koreksi
  yang datang setelah generate pertama (klaim/lembur yang baru
  disetujui, kasbon baru, perubahan komponen) tercermin. Sebelum
  hitung ulang, tautan baris lama dilepas: lembur/klaim/THR
  kembali "belum masuk payroll" dan pembayaran kasbon milik baris
  itu dihapus (kasbon yang sempat LUNAS karenanya kembali AKTIF
  bila sisa muncul lagi), jadi tidak ada potongan ganda dan tidak
  ada klaim yang hilang diam-diam. Baris **Terbayar** adalah final
  dan TIDAK pernah diubah generate; tetap **tidak ada** endpoint
  hapus payroll. Konsekuensi alur: koreksi bulan awal tahun
  mengharuskan generate ulang bulan Desember agar rekonsiliasi
  Pasal 17 memakai angka terbaru (rekonsiliasi mengecualikan
  baris periode yang sedang dihitung ulang dari akumulasi YTD).
  Generate & ubah status payroll hanya **Admin HR**; ekspor
  register/PPh/BPJS untuk Admin HR & Manajer (403 selain itu).

### C. Lembur (migrasi 009)

- `lembur` + `lembur_segm` (segmen pengali per baris). Hitungan
  murni di `services/lembur.rs`: upah sejam = dasar / pembagi
  parameter (173); dasar mengikuti Kepmenaker 102/2004 — pokok +
  tunjangan tetap, kecuali bila komponen tetap < `dasar_min_persen`
  (75) % dari keseluruhan upah maka 75% × total upah.
  HARI_KERJA: 1 jam × pengali_1 (1,5), sisanya × pengali_2 (2).
  HARI_LIBUR: pola 6_HARI → 7×2 + 1×3 + sisanya ×4; pola 5_HARI →
  8×2 + 1×3 + sisanya ×4. Pola ditentukan dari roster tanggal itu,
  else pola TETAP aktif (mengandung Sabtu → 6_HARI), else 5_HARI.
- Semua angka hitungan (dasar, upah sejam, total, segmen) adalah
  **snapshot** saat pengajuan; saat persetujuan final Admin HR/
  Manajer dapat mengirim `jam_realisasi` untuk menghitung ulang
  dengan dasar snapshot yang sama.
- Peringatan batas (4 jam/hari, 18 jam/minggu — parameter) dihitung
  saat baca untuk baris yang masih menunggu; tidak memblokir.
- Generate payroll otomatis memasukkan lembur Disetujui pada
  periode tanggalnya (`masuk_payroll`, `payroll_id` terisi) sebagai
  baris detail "Upah Lembur" kena pajak, tidak masuk dasar BPJS.

### D. Kalender & cuti (migrasi 010)

- `hari_libur` (NASIONAL/CUTI_BERSAMA/KHUSUS, nonaktif bukan hapus;
  tanggal unik → duplikat 409). Seed 25 hari 2026 dari SKB di file
  referensi proyek — data awal yang dapat diubah Admin HR/Manajer.
- `jenis_cuti` master data 16 jenis dengan `kuota_hari` (NULL =
  tanpa kuota), `satuan_kuota` HARI_KERJA/KALENDER, `berbayar`,
  `butuh_lampiran` + kategori lampiran, `khusus_gender` (saat ini
  hanya DATA — karyawan tidak memiliki kolom gender, jadi belum
  ditegakkan; tercatat jujur), `pengurang_kuota_tahunan` (jenis
  khusus UU yang memotong kuota tahunan — konsumsi dicatat di baris
  saldo TAHUNAN juga).
- Jumlah hari pengajuan dihitung server menurut satuan jenis:
  HARI_KERJA mengecualikan Sabtu/Minggu + hari libur aktif;
  KALENDER inklusif kalender.
- `saldo_cuti` (kuota_awal + dibawa − terpakai = sisa terhitung):
  dibuat malas (lazy) saat pengajuan/akses pertama per tahun.
  Pemeriksaan saldo saat pengajuan memperhitungkan hari yang
  **dipesan** pengajuan menunggu lain (anti overbooking); konsumsi
  resmi hanya saat **persetujuan final**, idempoten via penanda
  `saldo_dikonsumsi` (penolakan/pembatalan sebelum final tidak
  mengubah saldo; pembatalan sesudah final tidak mengembalikan —
  status akhir final, lihat §F).
- Pencocokan master untuk klien lama: `jenis_cuti_id` eksplisit,
  atau teks jenis dicocokkan nama persis → kode persis → nama master
  mengandung teks ("Sakit" → "Cuti Sakit"). Tanpa padanan: jenis
  bebas tanpa kuota (perilaku lama).
- Aturan lampiran sakit > 1 hari kini diperiksa pada **persetujuan
  final** (bukan saat pengajuan), memakai master bila tertaut
  (butuh_lampiran) atau pola teks lama ("sakit") bila tidak.

### E. Kontrak kerja (migrasi 011)

- `kontrak`: jenis PKWT/PKWTT, nomor, tanggal mulai/selesai (PKWT
  wajib selesai; PKWTT boleh kosong), masa percobaan (hanya PKWTT,
  maks 3 bulan → 400 bila dilanggar), snapshot gaji pokok/jabatan/
  divisi/nama saat dibuat, `kontrak_sebelumnya_id` untuk rantai
  perpanjangan/konversi, `kompensasi_snapshot` saat berakhir.
- Kompensasi PKWT = masa kerja (bulan, inklusif bulan berjalan) /
  pembagi parameter (`pkwt.kompensasi.pembagi`, bawaan 12) × upah
  sebulan snapshot. Estimasi dihitung live pada respons
  (`estimasi_kompensasi`) untuk kontrak berjalan; nilai final
  dibekukan saat status Berakhir/Dikonversi.
- Perpanjang: input `{tanggal_selesai_baru, nomor_kontrak_baru?}` —
  kontrak baru mulai sehari setelah kontrak lama selesai, nomor
  bawaan nomor lama + "-P"; kontrak lama → Diperpanjang.
  Dikonversi membuat baris PKWTT tertaut (kompensasi PKWT lama
  tetap terhitung). `GET /kontrak/segera-berakhir` (≤ 30 hari,
  hanya Berjalan) mengisi widget dashboard `kontrak_segera_berakhir`.

### F. Persetujuan berjenjang (migrasi 012)

- `services/persetujuan.rs` adalah satu-satunya sumber kebenaran
  alur untuk cuti, lembur, perjalanan: status tersimpan
  `MENUNGGU_ATASAN`/`MENUNGGU_HR`/`Disetujui`/`Ditolak`/`Dibatalkan`;
  klien mengirim AKSI (`Disetujui`/`Ditolak`/`Dibatalkan`); respons
  memuat `status` + `status_label` ("Menunggu Atasan", dst.).
  Status lama "Menunggu" dinormalisasi saat baca.
- Yang boleh memproses tingkat 1: akun yang tertaut ke karyawan
  atasan pengaju, atau Admin HR/Manajer; tingkat 2: Admin HR &
  Manajer; pembatalan: pemilik pengajuan (akun tertaut) atau Admin
  HR/Manajer. Peran Karyawan non-atasan selalu 403.
- **Status akhir bersifat FINAL**: aksi apa pun pada baris
  Disetujui/Ditolak/Dibatalkan → 400. Ini perubahan perilaku sadar
  dari ronde sebelumnya (dulu perjalanan bisa bolak-balik
  Disetujui↔Ditolak dengan sinkronisasi absensi dua arah). Fungsi
  repository `bersihkan_absensi_dinas` dipertahankan untuk koreksi
  data warisan, tetapi tidak lagi terjangkau alur API baru;
  sinkronisasi absensi Dinas kini hanya terjadi pada persetujuan
  FINAL perjalanan. Test lama disesuaikan pada titik ini dengan
  alasan terdokumentasi di README & test itu sendiri.
- Migrasi data: 012 (SQL) mengubah Menunggu → MENUNGGU_HR; langkah
  data satu kali di `seed_referensi` (penanda `status_berjenjang_v1`
  di tabel `penanda_migrasi_data`) menaikkan baris yang karyawannya
  memiliki atasan menjadi MENUNGGU_ATASAN, memetakan jenis cuti
  lama ke master, dan mengonsumsi saldo untuk cuti lama yang sudah
  Disetujui — semuanya idempoten & berpenanda.
- Dashboard: antrean persetujuan = jumlah cuti + perjalanan +
  lembur berstatus menunggu (kedua tingkat), masing-masing item
  membawa label tingkatnya.

### G. Seed referensi & contoh (`services/seed_referensi.rs`)

Berjalan setiap start setelah seed dasar, seluruhnya idempoten:
parameter bawaan, tabel PTKP/Pasal 17/TER, 16 jenis cuti, 25 hari
libur 2026, pemetaan data lama (berpenanda), dan data contoh —
atasan antar karyawan seed, variasi status PTKP (Nur Hidayah TK/0
berpoko tepat Rp8 jt sehingga payroll-nya mereproduksi Contoh 1
dokumen), saldo TAHUNAN tahun berjalan, komponen "Tunjangan
Jabatan" 10% PERSEN_POKOK ditugaskan ke Bambang & Budi, 3 kontrak
contoh (PKWT Dewi berakhir ±2 minggu dari tanggal seed agar widget
pengingat terlihat), 2 lembur contoh (1 Disetujui, 1 menunggu).

### H. Verifikasi ronde ini (2026-12-08)

- `cargo test`: **unit 28/28** (baru: mesin payroll Contoh 1/2/
  Desember, tarif TER, lembur jangkar dokumen, kalender/saldo,
  kontrak kompensasi, persetujuan) dan **integrasi 23/23** — hijau
  di **SQLite DAN MySQL 8.0.44**; database `karsa_test_%`
  dibersihkan sesudahnya.
- Migrasi 007–012: dari **DB kosong** (001→012, kedua dialek, lewat
  suite) dan **upgrade DB berpenduduk** binaan biner lama (lihat
  README untuk angka persisnya: data lama utuh, pemetaan jenis &
  status terbukti via SQL + API).
- **E2E curl MySQL 9/9** kelompok assertion & **uji browser lokal
  16/16 PASS, 0 error konsol aplikasi** (rincian di README).
- `next build` lolos (20 rute, termasuk `/parameter`, `/lembur`,
  `/kalender`, `/kontrak`, `/payroll/[id]`).
- Keadaan akhir: `karsa_db` di-seed ulang murni oleh biner baru
  (001–012, payroll 0), uploads kosong, server dimatikan, commit
  lokal tanpa push.

## 16. Pelengkapan SDM: komponen lengkap, gender, UMP/UMK, karier & SP, klaim & kasbon, audit, impor, rekap pajak, self-service, lokasi (migrasi 013–017)

### A. Migrasi 013–017 (dua dialek, eksplisit)

- **013**: `karyawan.jenis_kelamin/provinsi/kabupaten_kota` (nullable;
  baris lama tetap sah) + kolom lokasi di `absensi`
  (`lokasi_lat`, `lokasi_long`, `jarak_meter`, `penanda_lokasi`).
- **014**: `upah_minimum` (provinsi, kabupaten_kota nullable, tahun,
  nilai, aktif) + indeks wilayah+tahun; keunikan wilayah+tahun
  ditegakkan di lapisan validasi (409 bila ganda).
- **015**: `riwayat_karier` & `surat_peringatan` (status tersimpan
  hanya DICABUT/DIARSIPKAN; "AKTIF" adalah status **tampilan**
  terhitung dari `berlaku_sampai`).
- **016**: `kategori_klaim`, `klaim` (snapshot nama kategori),
  `kasbon`, `kasbon_pembayaran` dengan **UNIQUE (kasbon_id,
  payroll_id)** sebagai pengaman idempotensi tingkat basis data.
- **017**: `audit_log` (pengguna_id nullable + `pengguna_snapshot`
  teks — mengikuti prinsip snapshot §10: nama penampil tetap terbaca
  walau akun berubah/dinonaktifkan).

### B. Penegakan khusus gender cuti

Di `handlers/cuti.rs::create`, setelah jenis cuti master dimuat:
bila `jenis.khusus_gender` terisi (L/P) dan berbeda dari
`karyawan.jenis_kelamin` → 400 VALIDATION_ERROR. Karyawan lama tanpa
gender tercatat tidak diblokir (kolom nullable); aturan Sakit
>1 hari & saldo tidak berubah.

### C. Resolusi upah minimum (`services/upah.rs`)

Satu-satunya tempat logika peringatan: cari baris aktif tahun
berjalan untuk (provinsi, kabupaten_kota) karyawan; bila tidak ada,
fallback (provinsi, kabupaten_kota NULL). Peringatan hanya untuk
karyawan berstatus selain Nonaktif dengan gaji_pokok < nilai.
Endpoint `GET /upah-minimum/peringatan` dipakai daftar karyawan
(lencana) dan dashboard (hitungan) — satu sumber kebenaran.

### D. Klaim & kasbon di mesin payroll (`services/payroll.rs`)

Mengikuti pola lembur (§15C): klaim & kasbon diubah menjadi
`KomponenHitung` **sebelum** `hitung_payroll_bulanan` berjalan —
klaim sebagai PENGHASILAN `kena_pajak=false` (satu entri per klaim,
nama snapshot "Klaim {kategori}"), kasbon sebagai POTONGAN
`kena_pajak=false` ("Potongan Kasbon"). Karena itu PPh/bersih
konsisten tanpa mengubah mesin inti. Penandaan `masuk_payroll` +
baris `kasbon_pembayaran` ditulis **setelah** `create_resmi`
berhasil, di dalam iterasi karyawan yang sama. Idempotensi berlapis:
(1) generate melewati karyawan yang sudah punya baris periode itu
(pola lama), (2) klaim ter-flag tidak dipilih lagi, (3) UNIQUE
(kasbon_id, payroll_id). Sisa kasbon **tidak pernah disimpan** —
selalu nominal − Σ pembayaran, jadi tidak bisa menyimpang.

### E. Audit log (`services/audit.rs`)

`catat(...)` dipanggil handler setelah aksi utama berhasil.
Kegagalan insert audit ditelan dengan `eprintln!` — **disengaja**:
audit adalah catatan pendamping; menggagalkan aksi bisnis (mis.
generate payroll 16 karyawan) karena tabel audit bermasalah akan
lebih merugikan. Konsekuensinya: kelengkapan audit bersifat
best-effort dan halaman /audit menyatakan itu. Yang dicatat: aksi,
entitas, id, dan ringkasan teks yang memuat nilai lama→baru untuk
perubahan parameter.

### F. Impor CSV (`handlers/karyawan.rs::impor`)

Parser CSV ditulis tangan (tanpa crate baru): mendukung field
berkutip, pemisah `;`/`,` terdeteksi dari baris header, gaji
diterima dengan pemisah ribuan titik. Setiap baris melewati
`validasi_karyawan` yang sama dengan form + cek email duplikat;
kegagalan dicatat per baris (nomor baris di berkas, header = 1)
dan tidak membatalkan baris lain. Divisi baru lahir otomatis
karena divisi memang data dinamis dari kolom karyawan.

### G. Rekap PPh tahunan (`services/rekap.rs`)

Agregasi murni dari baris payroll tersimpan — tidak ada tabel baru.
PPh terutang: bila ada baris `bulan_terakhir` pada tahun itu,
dihitung ulang dengan `hitung_pph_tahunan` yang sama dipakai
rekonsiliasi Desember (bruto tahunan − biaya jabatan − iuran
karyawan, PTKP dari snapshot baris Desember) dan ditandai
`REKONSILIASI_DESEMBER`; bila tidak, Σ `pph21` bulanan ditandai
`JUMLAH_BULANAN`. Penanda sumber selalu tampil di UI & CSV agar
angka tidak pernah diklaim lebih resmi dari asalnya.

### H. Self-service (kepemilikan di lapisan handler/service)

`AuthUser.karyawan_id` (dari kolom users.karyawan_id yang sudah ada)
menjadi jangkar: handler cuti/lembur/klaim menolak pembuatan untuk
karyawan_id lain dengan 403 FORBIDDEN bila peran Karyawan; daftar
terfilter paksa ke karyawan sendiri; `GET /payroll/saya` +
penjagaan `GET /payroll/:id`. Manajer/Admin HR tidak berubah.
Frontend hanya mengunci pilihan (kenyamanan) — penegakan tetap di
server.

### I. Lokasi check-in (`handlers/absensi.rs::checkin`)

Parameter `kantor.lat/long/radius_meter` dibaca via `nilai_f64`;
**radius ≤ 0 = fitur mati** (bawaan seed 0; endpoint parameter
hanya menerima angka sehingga "kosong" tidak mungkin — 0 adalah
penanda matinya). Bila aktif: tanpa koordinat → TANPA_LOKASI;
dengan koordinat → jarak haversine ke titik kantor, penanda
DALAM_RADIUS/LUAR_RADIUS. Koordinat & jarak disimpan sebagai
snapshot di baris absensi. Tidak ada jalur kode yang menolak
check-in karena lokasi.

## 17. Perluasan: THR, pesangon, pelatihan & sertifikasi, PDP, cabang (migrasi 018–022)

### A. Migrasi 018–022 (dua dialek, eksplisit)

- **018**: tabel `cabang` + `karyawan.cabang_id` (nullable).
- **019**: `jadwal_thr` + `thr_penerima` (snapshot + payroll_id).
- **020**: `ref_pesangon_band`, `ref_upmk_band`, `alasan_phk`,
  `pesangon` (catatan snapshot penuh).
- **021**: `pelatihan` (status sertifikat terhitung, tidak disimpan).
- **022**: `permintaan_pdp`.

### B. THR (`services/thr.rs`)

Rumus Permenaker 6/2016 Pasal 3 sebagai fungsi murni
(`hitung_thr`): masa kerja ≥ 12 bulan → 1× upah sebulan;
1–<12 bulan → prorata bulan/12 × upah (dibulatkan); < 1 bulan → 0.
Masa kerja dihitung dalam **bulan penuh** dari `tanggal_masuk`
ke `tanggal_bayar` jadwal. **Upah sebulan** (`upah_sebulan`,
dipakai juga pesangon) = gaji pokok + komponen PENGHASILAN
ber-flag `tetap` dari penugasan aktif (NOMINAL/PERSEN_POKOK/
MANUAL bernilai) — flag `tetap` pada definisi komponen adalah
penanda "tunjangan tetap" yang dimaksud dokumen. Jadwal dibuat
per tahun (unik per tahun → 409), penerima **dibekukan sebagai
snapshot** saat buat/hitung-ulang (hanya selama RENCANA).
Generate payroll menambahkan baris "THR <tahun>" sebagai
KomponenHitung `kena_pajak=true` untuk jadwal TERBAYAR yang
tanggal bayarnya jatuh pada periode itu; penerima ditandai
`payroll_id` sesudahnya. **Perlakuan pajak yang dipilih:** THR
digabung ke bruto bulan pembayaran (tarif TER bulan itu) —
didokumentasikan di README sebagai perlu konfirmasi konsultan
pajak karena file proyek tidak mendokumentasikan perlakuan
khusus THR.

### C. Pesangon (`services/pesangon.rs`)

Tabel masa kerja PP 35/2021 Pasal 40 ayat (2) & (3) disimpan
sebagai DATA (`ref_pesangon_band`/`ref_upmk_band`, di-seed dari
konstanta `PITA_PESANGON`/`PITA_UPMK` yang juga menjadi jangkar
unit test titik batas: pesangon 11→1, 12→2, 95→8, 96→9;
UPMK 35→0, 36→2, 287→8, 288→10). Pengali per alasan PHK ada di
tabel `alasan_phk` (ringkasan Pasal 41–56) dan **ditampilkan**
di UI. Rumus: nominal = bulan_tabel × pengali_alasan × upah
sebulan (dibulatkan); total = pesangon + UPMK + penggantian hak
(manual). `POST /pesangon/hitung` = pratinjau tanpa simpan;
`POST /pesangon` menyimpan **snapshot penuh** (nama, alasan,
pengali, masa kerja, upah, bulan & nominal per komponen) agar
catatan kebal perubahan referensi/gaji. Contoh terdokumentasi
di unit test: 63 bulan, upah Rp8 jt, pengali 1×/1× →
pesangon 6 bulan Rp48 jt + UPMK 2 bulan Rp16 jt = Rp64 jt.

### D. Pelatihan & sertifikasi (`services/pelatihan.rs`)

Status sertifikat adalah fungsi murni dari `berlaku_sampai`:
lewat → KEDALUWARSA; ≤ 60 hari → MENDEKATI_KEDALUWARSA; selain
itu (termasuk tanpa tanggal) → AKTIF. Dashboard memakai fungsi
yang sama untuk widgetnya (satu sumber kebenaran). Sertifikat
fisik memakai sistem dokumen dengan pemilik PELATIHAN dan
kategori "Sertifikat" (sudah ada di daftar kategori). Peran
Karyawan hanya melihat pelatihannya sendiri (filter paksa di
handler, pola self-service §16H).

### E. Permintaan PDP (`handlers/pdp.rs`)

Khusus Admin HR; ditampilkan sebagai tab di halaman Audit.
`ditangani_oleh` dibekukan sebagai snapshot nama akun pemroses
saat status meninggalkan MENUNGGU; `tanggal_selesai` terisi saat
SELESAI. **Keputusan terdokumentasi:** status SELESAI pada jenis
PENGHAPUSAN tidak menyentuh data inti — tabel ini mencatat
proses; tindak lanjut penonaktifan/anonimisasi adalah tindakan
manual Admin HR di luar sistem (prinsip arsip §13 tetap berlaku).

### F. Cabang (`handlers/cabang.rs`)

Master data biasa + `karyawan.cabang_id`. Filter daftar karyawan
(`list_cabang` di repository) dan hitungan dashboard bersifat
**tampilan saja**: tidak ada kolom kepemilikan, tidak ada
penyaringan per peran, tidak ada perubahan otorisasi — semua
peran melihat semua cabang. Ini SENGAJA bukan multi-tenant;
isolasi antar perusahaan tetap menunggu keputusan user.

## 18. Absensi online: foto kamera + GPS (migrasi 023)

### A. Data (`migrations/*/023_absensi_foto.sql`)

Satu-satunya perubahan skema: `absensi.foto_masuk` &
`absensi.foto_keluar` (VARCHAR/TEXT nullable) — path relatif berkas
foto di folder unggahan, format `absensi/<uuid>.<ekstensi>`.
Struktur absensi memang satu baris per karyawan per hari
(jam_masuk & jam_keluar sebaris), jadi dua kolom ini menampung
foto masuk dan foto keluar hari itu. Baris lama & baris absensi
manual: NULL. Foto absensi **bukan dokumen**: tidak ada baris di
tabel `dokumen`, tidak tampil di Arsip Dokumen, dan nama fisiknya
tidak pernah keluar dalam respons — respons hanya memuat
`foto_masuk_url`/`foto_keluar_url` (URL endpoint ber-token).

### B. Endpoint self-service (`handlers/absensi.rs`)

`POST /absensi/masuk-online` & `POST /absensi/keluar-online`
(multipart: `foto`, `lat`, `long`). Keputusan-keputusan yang
ditegakkan di handler:

- **Selalu untuk pemanggil sendiri.** Endpoint tidak membaca
  `karyawan_id` dari klien (field itu diabaikan secara eksplisit);
  karyawan diambil dari `AuthUser.karyawan_id`. Hanya peran
  **Karyawan** yang boleh memakai endpoint ini (403 untuk Admin
  HR/Manajer — mereka tetap memakai pencatatan manual
  `/absensi/checkin|checkout`, yang tidak berubah perilakunya).
- **Foto divalidasi seperti dokumen**: dibaca streaming per chunk,
  berhenti > 5 MB → 413, total body > 25 MB → 413; tipe dari
  **magic bytes** dan hanya JPEG/PNG yang diterima (selain itu
  415). Nama simpan UUID + ekstensi dari deteksi magic, disimpan
  di subfolder `absensi/` pada `upload_dir` yang sama.
- **Duplikat tegas (berbeda dari check-in manual yang idempoten):**
  masuk kedua di hari yang sama → **409 CONFLICT**; keluar kedua
  → 409; keluar sebelum masuk → **404** (selaras pesan check-out
  manual "lakukan check-in dulu"). Baris hari ini yang sudah
  tercatat **Izin/Dinas** → 409. Baris kosong tanpa jam masuk
  (mis. "Alpa" bawaan seed) **diisi** (`AbsensiRepository::isi_masuk`)
  — satu hari tetap satu baris.
- **Keterlambatan & lembur memakai logika yang sama persis**
  dengan jalur manual: resolusi jadwal (roster > pola tetap) +
  snapshot jadwal untuk masuk; hitung lembur dari snapshot baris
  untuk keluar; baris kemarin lintas tengah malam dapat ditutup
  pagi ini; jam keluar lebih awal dari jam masuk (hari sama) →
  400. Karyawan Nonaktif → 400 (aturan lama).
- **Lokasi memakai helper yang sama** (`proses_lokasi`, hasil
  refaktor dari check-in manual): parameter `kantor.*`, haversine,
  penanda DALAM_RADIUS/LUAR_RADIUS/TANPA_LOKASI; tanpa koordinat
  → TANPA_LOKASI dan absensi tetap diterima. Snapshot lokasi
  utama adalah milik absen **masuk**; absen keluar hanya mengisi
  penanda bila baris belum memilikinya.

### C. Parameter `absensi.foto_wajib`

Kunci baru kelompok **Lainnya** (seed di `PARAM_BAWAAN`, nilai
bawaan `1`, rentang sah 0–1, satuan YA/TIDAK). Bila Admin HR
mematikannya (`0`), endpoint online menerima tanpa foto
(`foto_masuk/foto_keluar` NULL) untuk perangkat tanpa kamera.
Penegakan di backend (`siapkan_online`): parameter tak terbaca →
dianggap wajib. Mengubahnya membuat versi parameter baru seperti
kunci lain (tercatat di riwayat & audit).

### D. Pengambilan foto (`GET /absensi/:id/foto/masuk|keluar`)

Otorisasi per berkas: pemilik sendiri (`AuthUser.karyawan_id` =
karyawan baris), **atasan langsung** karyawan itu, Admin HR, dan
Manajer boleh; karyawan lain → 403; baris/foto tidak ada → 404;
jenis selain masuk/keluar → 400. Respons `image/jpeg|png` dengan
disposisi inline. Karena perlu header Authorization, frontend
mengambilnya sebagai blob (`api.blobUrl`) untuk thumbnail &
lightbox — bukan `<img src>` langsung.

### E. Frontend (`web/src/app/absensi/page.tsx`)

- Peran **Karyawan** melihat **Panel Absensi Online** (bukan lagi
  kartu pencatatan manual): status hari ini dari baris miliknya,
  tombol besar ABSEN MASUK/ABSEN KELUAR, alur kamera
  `getUserMedia` (pratinjau video → Ambil Foto → canvas → JPEG)
  dan status GPS `navigator.geolocation`. Kamera ditolak/tidak
  tersedia → pesan eksplisit bahwa foto wajib + jalur darurat
  (pencatatan manual oleh HR / parameter dimatikan). Panel membaca
  `absensi.foto_wajib` dari `GET /parameter` untuk menawarkan
  "Kirim tanpa foto" hanya bila diizinkan.
- Semua peran: tabel rekap kini punya kolom **Foto** (thumbnail
  masuk & keluar, klik → lightbox ukuran penuh) dan tautan
  **🗺️ Peta** (Google Maps dari koordinat snapshot) di sel Lokasi.
  Filter & linimasa yang ada tidak berubah; pola jam kerja &
  roster tetap seperti sebelumnya.

## 19. Aturan lembur & rekap absensi (migrasi 024)

### A. Migrasi 024 (dua dialek, eksplisit)

- Tabel baru `perintah_lembur`: `karyawan_id`, `tanggal`,
  `jam_mulai_rencana`, `jam_selesai_rencana`, `tugas`,
  `dibuat_oleh_id` (nullable) + `dibuat_oleh_nama` (snapshot teks —
  riwayat tidak bergantung pada akun pembuat), `status`
  (AKTIF/TERPAKAI/DIBATALKAN), `dibuat_pada`, `diubah_pada`.
- `lembur` bertambah: `perintah_id` (nullable),
  `realisasi_mulai`/`realisasi_selesai` (nullable),
  `durasi_rencana_menit`, `durasi_realisasi_menit`,
  `durasi_dibayar_menit` (nullable INT — baris lama NULL, respons
  API menampilkannya sebagai null).
- `hari_libur.lembur_berlaku` BOOLEAN bawaan true.
- `absensi.jadwal_toleransi_snapshot` INT nullable: toleransi
  (menit) pola/roster yang berlaku saat baris dibuat, diisi oleh
  `checkin` & `masuk_online` sejak migrasi ini. Baris lama NULL —
  konsumennya (rekap) memperlakukannya sebagai 0 (lihat §19F).

### B. Parameter kebijakan lembur (`services/parameter.rs`)

`KonteksLembur` kini juga membaca `lembur.mode` (teks),
`lembur.minimum_menit`, `lembur.pembulatan_menit` (dijaga ≥ 1),
`lembur.batas_hari_pengajuan` — semuanya dari versi parameter yang
berlaku pada **tanggal lembur**, dengan fallback aman bila kunci
belum terseed (PENGAJUAN/0/1/0). PUT parameter pada umumnya
menolak nilai non-numerik; `lembur.mode` dikecualikan secara
eksplisit di `handlers/parameter.rs::update_mode_lembur` (validasi
enum PERINTAH/PENGAJUAN/HIBRIDA, alasan wajib, audit log) karena
nilainya teks.

### C. Perintah lembur (`handlers/perintah.rs`, `repositories/perintah_lembur.rs`)

- Buat: Admin HR, Manajer, atau akun yang adalah atasan langsung
  karyawan tujuan (selain itu 403). Karyawan Nonaktif → 400.
  Durasi rencana perintah ikut diperiksa ke batas jam (§19E).
- Daftar: Karyawan hanya melihat perintah untuk dirinya; peran
  lain dapat memfilter `karyawan_id` & `status`.
- Batal: `PUT /perintah-lembur/:id/status` hanya menerima
  `Dibatalkan`, hanya dari status AKTIF, oleh pembuat/atasan/HR.
  Tidak ada penghapusan — sesuai prinsip arsip-bukan-hapus.
- Penautan dari pengajuan (`handlers/lembur.rs::create`):
  - **PERINTAH**: `perintah_id` diberikan → divalidasi (milik
    karyawan, tanggal sama, status AKTIF). Tidak diberikan →
    dicari perintah AKTIF pertama untuk karyawan & tanggal itu;
    tidak ada → 400 "tidak ada perintah lembur (SPL) aktif…".
  - **HIBRIDA**: opsional; bila diberikan divalidasi sama.
  - **PENGAJUAN**: `perintah_id` diabaikan (disimpan NULL).
- Perintah berstatus **TERPAKAI** saat pengajuan penautnya mencapai
  status final apa pun (Disetujui/Ditolak/Dibatalkan) —
  `selesaikan_perintah` dipanggil dari `update_status` final.

### D. Realisasi & durasi dibayar (`services/lembur.rs`)

Fungsi murni `durasi_dibayar_menit(rencana, realisasi, minimum,
pembulatan)`: basis = realisasi bila ada, selain itu rencana;
basis dibatasi rencana (`min`); basis < minimum → 0; lalu
dibulatkan ke bawah ke kelipatan pembulatan. `total_jam`,
`total_upah`, dan segmen snapshot selalu dihitung dari durasi
dibayar (`hitung_ulang_durasi` di handler), sehingga yang masuk
payroll adalah durasi dibayar. Realisasi diisi lewat
`PUT /lembur/:id/realisasi` oleh pemilik pengajuan (akun tertaut)
atau atasan langsungnya, hanya selama status masih menunggu;
persetujuan final (termasuk jalur `jam_realisasi` lama untuk hari
libur — diperlakukan sebagai penimpa durasi realisasi)
menghitung ulang dari realisasi terakhir sebelum snapshot upah
dikunci. Rencana/realisasi yang melintasi tengah malam dihitung
dengan aturan +24 jam yang sama seperti durasi rencana.

### E. Batas jam & batas pengajuan (`handlers/lembur.rs::cek_batas_jam`)

Saat pengajuan dibuat (dan perintah dibuat): jumlah
`durasi_dibayar_menit` baris lembur karyawan pada tanggal itu
dengan status menunggu/disertujui + durasi baru > maks per hari
→ 400; akumulasi Senin–Minggu tanggal lembur > maks per minggu
→ 400. **Penegakan hanya untuk jenis HARI_KERJA**: PP 35/2021
Pasal 26 ayat (1) membatasi lembur "pada hari kerja" dan ayat (2)
mengecualikan hari istirahat mingguan/libur resmi; pola
Kepmenaker HARI_LIBUR memang berjalan 9–11 jam. Karena alasan yang
sama, kolom `peringatan` pada respons lembur (dihitung saat
dibaca untuk baris menunggu) kini hanya menjumlahkan baris
HARI_KERJA. Batas hari pengajuan: `lembur.batas_hari_pengajuan`
> 0 dan tanggal lembur < hari ini − N → 400. Flag hari libur:
tanggal yang cocok dengan hari libur **aktif** berflag
`lembur_berlaku = false` → 400 di semua mode (diperiksa sebelum
penautan perintah).

### F. Rekap absensi periode (`services/rekap_absensi.rs`, `handlers/absensi.rs`)

`GET /absensi/rekap-periode?dari&sampai` (wajib keduanya, format
tanggal sah, sampai ≥ dari, rentang ≤ 366 hari). Pengelompokan
murni ada di `services/rekap_absensi.rs::susun` (teruji unit):
per karyawan terhitung hadir/terlambat/alpa/izin/dinas + hari
tercatat; hasil diurutkan total menit terlambat menurun.
**Menit terlambat per baris** = `jam_masuk` − (jam mulai pada
`jadwal_masuk_snapshot` + toleransi), hanya untuk baris berstatus
Terlambat dengan jam masuk & snapshot jadwal; toleransi dibaca
dari `jadwal_toleransi_snapshot` pada baris itu sendiri, dan
**baris lama (pra-024) yang snapshot toleransinya NULL dihitung
dengan toleransi 0** — persisnya: bukan toleransi pola saat ini,
karena pola dapat berubah sesudah baris dibuat. Untuk Admin
HR/Manajer, karyawan Nonaktif dikeluarkan dari hasil; peran
Karyawan hanya menerima baris karyawan yang tertaut ke akunnya.
Ekspor CSV memakai himpunan yang sama, satu baris per karyawan,
rincian tanggal digabung "; ". Endpoint rekap mingguan lama tidak
diubah.

### G. Frontend

- `web/src/app/lembur/page.tsx`: kartu **Perintah Lembur (SPL)**
  (daftar + buat/batalkan untuk Admin HR/Manajer, mode kebijakan
  ditampilkan), pemilih perintah tertaut pada form pengajuan
  (difilter karyawan & tanggal; wajib di mode PERINTAH), kolom
  realisasi opsional pada form, rincian durasi
  rencana/realisasi/dibayar di tabel, dan editor realisasi inline
  pada baris menunggu untuk pemilik/atasan.
- `web/src/app/kalender/page.tsx`: kolom **Lembur** (Berlaku/Tidak
  berlaku) + tombol ubah flag untuk Admin HR/Manajer.
- `web/src/app/parameter/page.tsx`: modal ubah untuk
  `lembur.mode` memakai pemilih tiga mode; parameter numerik baru
  tampil data-driven seperti parameter lain (label, satuan,
  penanda KEBIJAKAN dari seed).
- `web/src/app/rekap-absensi/page.tsx` (baru, menu "Rekap Absensi"
  di bawah Absensi): pemilih periode bawaan bulan berjalan, tabel
  per karyawan dengan chip Telat ×N / Alpa ×N, total telat format
  "1 jam 5 menit"/"45 menit", baris ter-expand memuat rincian
  tanggal telat (dengan menit) & tanggal alpa, tombol ekspor CSV.
