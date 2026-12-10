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
  (`DELETE /dokumen/:id`, Admin HR; bisa dipulihkan — panel dokumen
  menampilkan seksi "Dokumen Terarsip" khusus Admin HR dengan
  tombol Pulihkan; daftar API mendukung `?termasuk_arsip=true`
  khusus Admin HR). Aturan standar:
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

## Pengembangan Indonesia (ronde 2026-12-08, migrasi 007–012)

Penerapan penuh dokumen rancangan `RANCANGAN_KARSA_INDONESIA.md`
(Bab 3–7 & 11) ke aplikasi asli. Panduan mencoba:
**PANDUAN_TESTING_LOKAL.md**. Detail teknis: PENJELASAN_KODE.md §15.

- **Pengaturan Parameter (migrasi 007).** Semua persen & angka
  perhitungan kini **parameter berversi** di tabel `parameter_sistem`
  (32 kunci: BPJS Kesehatan, BPJS Ketenagakerjaan, Pajak, Lembur,
  Lainnya): Admin HR mengubah → **versi baru, bukan menimpa**; nilai
  di luar rentang sah → 400; penanda **menyimpang dari regulasi** +
  tombol kembalikan ke regulasi; riwayat lengkap. Tabel referensi
  pajak sebagai DATA: `ref_ptkp` (8 status), `ref_tarif_pasal17`,
  `ref_tarif_ter` (**125 lapisan A/B/C lengkap**, terverifikasi
  silang terhadap semua lapisan yang terdokumentasi di dokumen
  rancangan & file referensi regulasi; sumber transkripsi publik
  Lampiran PP 58/2023 — **tetap wajib verifikasi konsultan pajak**).
  Plafon upah JP memakai **Rp11.086.300** (terkonfirmasi berlaku
  1 Maret 2026, pemberitahuan BPJS B/1226/022026), bukan angka lama
  dokumen. Perhitungan selalu memakai versi parameter yang berlaku
  pada periode perhitungan.
- **Payroll RESMI menggantikan rumus contoh (migrasi 008).**
  Komponen gaji sebagai data (`komponen_gaji` + penugasan per
  karyawan dengan override); karyawan punya `status_ptkp` tervalidasi
  (TK/0–K/3), NPWP, kelas risiko JKK, saklar ikut BPJS, bank.
  Bruto pajak = pokok + penghasilan kena pajak + premi **JKK/JKM
  perusahaan** (PMK 168/2023 Pasal 5(3), mengikuti Contoh 1 & 2
  dokumen — premi Kesehatan perusahaan **tidak** dimasukkan,
  didokumentasikan di §15). PPh bulanan = **TER × bruto**; Desember /
  bulan terakhir direkonsiliasi tahunan Pasal 17 + PTKP + biaya
  jabatan. Setiap baris payroll menyimpan **rincian snapshot**
  (`payroll_detail`) — slip tidak berubah saat parameter berubah.
  Halaman **slip gaji** per baris (cetak via `window.print`) +
  ekspor CSV register, daftar PPh 21, daftar iuran BPJS.
  **Kriteria angka (test otomatis):** TK/0 pokok Rp8 jt → PPh
  **121.008**, bersih **7.558.992**; K/1 pokok Rp15 jt + tunjangan
  jabatan 10% → PPh **1.164.702**, bersih **14.774.435**; Desember
  kasus pertama → PPh **423.212**.
- **Lembur (migrasi 009).** Pengajuan lembur dengan snapshot hitungan
  server: upah sejam = upah sebulan / 173 (parameter); dasar upah
  mengikuti aturan 75% Kepmenaker 102/2004; pengali hari kerja
  1,5/2, hari libur pola 5 hari 2/3/4 & pola 6 hari 2/3/4 (semua
  parameter). Lembur **Disetujui otomatis masuk payroll** periode itu
  sebagai penghasilan; peringatan batas 4 jam/hari & 18 jam/minggu
  tampil di daftar persetujuan.
- **Kalender & cuti Indonesia (migrasi 010).** `hari_libur` ter-seed
  **25 hari 2026** (17 nasional + 8 cuti bersama — data awal SKB yang
  dapat diubah Admin HR/Manajer). Jenis cuti menjadi **master data**
  (16 jenis: Tahunan 12 hari kerja, Sakit, Melahirkan 90, dst.) —
  bukan enum hardcode. `saldo_cuti` per karyawan/tahun: pengajuan
  melebihi saldo → **400**; persetujuan final mengonsumsi saldo
  (idempoten); jenis cuti lama terpetakan ke master saat upgrade.
- **Kontrak kerja (migrasi 011).** PKWT/PKWTT dengan snapshot
  gaji/jabatan, estimasi **kompensasi PKWT = masa kerja (bulan) / 12
  × upah sebulan** (pembagi adalah parameter), perpanjang membuat
  baris baru tertaut, konversi PKWT→PKWTT, dashboard widget
  **Kontrak Akan Berakhir** (H-30/H-7).
- **Persetujuan berjenjang (migrasi 012).** `karyawan.atasan_id` +
  alur generik cuti/lembur/perjalanan: **MENUNGGU_ATASAN →
  MENUNGGU_HR → Disetujui** (ditolak di tingkat mana pun langsung
  final); tanpa atasan langsung tingkat HR. Tingkat 1: akun atasan
  tertaut atau Admin HR/Manajer; tingkat 2: Admin HR/Manajer.
  Respons memakai `status` (kode) + `status_label` ramah.
  **Perubahan perilaku sadar:** status akhir kini **final** — tidak
  bisa lagi bolak-balik Disetujui↔Ditolak lewat API (test lama
  disesuaikan dengan alasan ini, cakupan dipertahankan).
- **Seed testing:** parameter + referensi pajak, saldo tahun berjalan,
  libur 2026, variasi status PTKP karyawan seed, 3 kontrak contoh
  (satu PKWT berakhir ≤ 30 hari agar pengingat terlihat), 2 lembur
  contoh, komponen *Tunjangan Jabatan* 10% ditugaskan ke
  Bambang/Budi. Semua seed idempoten.

## Pelengkapan SDM (ronde 2026-12-09, migrasi 013–017)

Melengkapi kekurangan ronde lalu + modul SDM Indonesia yang belum ada.
Detail teknis: PENJELASAN_KODE.md §16. Skenario uji: PANDUAN_TESTING_LOKAL.md.

- **Edit definisi komponen gaji lengkap.** `PUT /komponen-gaji/:id`
  kini menerapkan semua field termasuk `aktif`, dan UI menyediakan
  form edit penuh (nama, jenis, basis, nilai bawaan, kena pajak,
  dasar BPJS, aktif) dengan validasi yang sama seperti buat baru.
  Gerbang peran sama dengan buat baru: Admin HR & Manajer.
- **Gender karyawan & penegakan khusus gender (migrasi 013).**
  Kolom `jenis_kelamin` (L/P, tervalidasi) di karyawan + form + seed.
  Pengajuan cuti yang jenisnya ber-`khusus_gender` tidak cocok
  (mis. Cuti Melahirkan untuk karyawan L) ditolak **400**.
- **UMP/UMK (migrasi 014).** Tabel master `upah_minimum`
  (provinsi, kabupaten/kota opsional, tahun, nilai, aktif) + CRUD
  Admin HR di halaman Parameter. Karyawan punya kolom `provinsi` &
  `kabupaten_kota` (pemilih dari master). Peringatan otomatis:
  lencana di daftar karyawan + hitungan dashboard bila gaji pokok
  karyawan aktif < upah minimum tahun berjalan wilayahnya
  (kabupaten/kota didahulukan, fallback provinsi).
  **Seed UMP/UMK 2026** (berlaku 1 Jan 2026, dasar PP 49/2025;
  diumumkan ±24 Des 2025): DKI Jakarta 5.729.876 (Kepgub 1142/2025),
  Jambi 3.471.497 (SK Gub 1153/2025), UMK Kota Jambi 3.868.963
  (SK Gub 1201/KEP.GUB/DISNAKERTRANS-3.3/2025), UMK Muaro Jambi
  3.651.917, Jawa Barat 2.317.601, Jawa Tengah 2.327.386,
  DI Yogyakarta 2.417.495, Jawa Timur 2.446.880, Banten 3.100.881,
  Bali 3.207.459, Sumatera Utara 3.228.949, Sumatera Selatan
  3.942.963, Riau 3.780.495, Kepulauan Riau 3.879.520,
  Kalimantan Timur 3.762.431, Sulawesi Selatan 3.921.088,
  Sulawesi Utara 4.002.630, Lampung 3.047.734. Sumber: kompilasi
  Kemnaker & Kompas atas SK Gubernur masing-masing provinsi,
  terverifikasi silang ≥2 sumber, diakses **2026-12-09**. Provinsi
  yang tidak terverifikasi TIDAK di-seed. Satu karyawan contoh
  (Eko, Jakarta, Rp5,2 jt) sengaja di bawah UMP DKI agar peringatan
  terlihat.
- **Riwayat karier & surat peringatan (migrasi 015).**
  `riwayat_karier` (tanggal efektif, jenis MUTASI/PROMOSI/DEMOSI/
  PERUBAHAN_JABATAN/PERUBAHAN_GAJI/LAINNYA, snapshot teks dari→ke,
  keterangan) dan `surat_peringatan` (SP1/SP2/SP3, tanggal, alasan,
  berlaku_sampai, status tampilan dihitung AKTIF/DICABUT/DIARSIPKAN;
  tanpa hapus fisik — hanya cabut/arsip). Panel di modal karyawan;
  widget dashboard "SP Aktif".
- **Klaim & kasbon (migrasi 016).** Klaim memakai master
  `kategori_klaim` (Admin HR dapat menambah), persetujuan berjenjang
  generik yang sama, lampiran lewat sistem dokumen (pemilik KLAIM,
  kategori "Bukti Klaim"). Klaim Disetujui final & belum masuk
  payroll otomatis masuk generate payroll bulan tanggal klaim
  sebagai penghasilan **non-kena-pajak** (satu baris rincian per
  klaim, ter-flag `masuk_payroll`, idempoten). Bila payroll bulan
  tanggal klaim SUDAH digenerate sebelum klaim disetujui, jalankan
  generate ulang untuk bulan itu: baris yang masih "Proses"
  dihitung ulang dan klaim masuk (baris "Terbayar" tidak berubah).
  Kasbon: sisa =
  nominal − pembayaran tercatat (`kasbon_pembayaran` unik per
  payroll); generate memotong `min(cicilan, sisa)` sebagai potongan
  non-pajak bersnapshot; status menjadi LUNAS saat sisa 0; payroll
  yang di-generate ulang tidak menggandakan — baris "Proses"
  dihitung ulang dari sisa terkini (pembayaran lama baris itu
  diganti, bukan ditambah) dan baris payroll per periode tetap
  unik per karyawan. Halaman `/klaim` dua tab.
- **Audit log (migrasi 017).** Tabel `audit_log` ditulis dari
  lapisan service/handler untuk aksi penting (parameter, karyawan,
  akun, payroll, keputusan persetujuan, komponen, kontrak, klaim,
  kasbon, impor). Halaman `/audit` khusus Admin HR (filter entitas
  + pencarian teks). **Keputusan terdokumentasi: kegagalan menulis
  audit TIDAK menggagalkan aksi utama** (dicatat ke stderr, aksi
  lanjut) — audit adalah catatan pendamping, bukan syarat transaksi.
- **Impor karyawan CSV.** `POST /karyawan/impor` (Admin HR,
  multipart) + `GET /karyawan/impor/template`. Pemisah `;` atau `,`
  terdeteksi dari header; validasi per baris memakai validator yang
  sama dengan form; laporan JSON per baris (berhasil/gagal + alasan);
  satu baris gagal tidak membatalkan baris lain; divisi baru dibuat
  otomatis; atasan dipetakan dari kolom `atasan_email`.
- **Rekap PPh tahunan.** Halaman `/rekap-pajak` + ekspor CSV:
  per karyawan per tahun dari baris payroll tersimpan (bruto,
  pengurang = BPJS karyawan + biaya jabatan terhitung, PPh terutang,
  PPh dibayar, selisih). Bila tahun punya baris Desember resmi, PPh
  terutang dihitung ulang rekonsiliasi Pasal 17 (sumber ditandai
  "Rekonsiliasi Desember"); bila tidak, jumlah PPh bulanan (ditandai
  "Jumlah Bulanan"). **Label resmi tampilan: "Rekap internal (format
  menyerupai 1721-A1)" — bukan formulir DJP.**
- **Self-service karyawan.** Akun berperan Karyawan hanya bisa
  mengajukan cuti/lembur/klaim untuk karyawan yang tertaut ke
  akunnya (untuk orang lain → **403**), dan daftar Cuti/Lembur/
  Klaim/Kasbon & payroll terfilter miliknya. Halaman `/slip-saya`
  (daftar slip sendiri + buka slip). `karyawan_id` kini terekspos
  di respons login/`/auth/me`.
- **Lokasi check-in (opsional).** Parameter kelompok Lainnya
  `kantor.lat`, `kantor.long`, `kantor.radius_meter` (bawaan 0 =
  **fitur mati**; radius ≤ 0 berarti nonaktif karena endpoint
  parameter hanya menerima angka). Bila aktif, web meminta
  geolocation dan mengirim koordinat; backend menyimpan snapshot
  koordinat + jarak haversine + penanda DALAM_RADIUS/LUAR_RADIUS/
  TANPA_LOKASI (migrasi 013). Izin ditolak/tidak ada koordinat →
  check-in **tetap berhasil** sebagai TANPA_LOKASI; lokasi tidak
  pernah menolak absensi. Penanda tampil di rekap absensi.

## Perluasan THR, Pesangon, Pelatihan, PDP, Cabang (ronde 2026-12-09 sore, migrasi 018–022)

Menyamakan aplikasi asli dengan prototipe yang dilengkapi.
Detail teknis: PENJELASAN_KODE.md §17.

- **THR (migrasi 019).** Jadwal per tahun (tanggal bayar diatur
  Admin HR) + daftar penerima bersnapshot. Perhitungan
  Permenaker 6/2016: masa kerja ≥ 12 bulan = 1× upah sebulan;
  1–<12 bulan = prorata masa_kerja/12 × upah sebulan; upah
  sebulan = gaji pokok + tunjangan **tetap** (komponen penghasilan
  ber-flag `tetap`). Status RENCANA/TERBAYAR; hitung ulang hanya
  selama RENCANA. THR TERBAYAR masuk payroll bulan tanggal bayar
  sebagai penghasilan **kena pajak** yang digabung ke bruto bulan
  pembayaran (tarif TER bulan itu). **Catatan pajak:** file proyek
  tidak mendokumentasikan perlakuan khusus THR, jadi pilihan ini
  (penghasilan kena pajak biasa di bulan pembayaran) **perlu
  konfirmasi konsultan pajak** sebelum produksi. Halaman `/thr`.
- **Pesangon (migrasi 020).** Kalkulator + catatan PHK. Tabel
  masa kerja PP 35/2021 Pasal 40 (pesangon 1–9 bulan, UPMK
  2–10 bulan) dan pengali 14 alasan PHK (ringkasan Pasal 41–56)
  adalah **data referensi** yang ditampilkan di halaman
  `/pesangon`. Catatan menyimpan snapshot penuh (pengali, masa
  kerja, upah, nominal per komponen, penggantian hak manual,
  total) berstatus RENCANA/TERBAYAR. Angka pengali adalah
  ringkasan regulasi — **wajib verifikasi konsultan hukum**
  sebelum pembayaran nyata.
- **Pelatihan & sertifikasi (migrasi 021).** CRUD di halaman
  `/pelatihan` + panel ringkas di modal karyawan + widget
  dashboard. Status sertifikat dihitung: KEDALUWARSA /
  MENDEKATI_KEDALUWARSA (≤ 60 hari) / AKTIF. Sertifikat fisik
  lewat sistem dokumen (pemilik PELATIHAN, kategori "Sertifikat").
- **Permintaan hak UU PDP (migrasi 022).** Pencatatan proses
  permintaan AKSES/PERBAIKAN/PENGHAPUSAN/KEBERATAN (khusus
  Admin HR, tab di halaman Audit). Status SELESAI **tidak**
  menghapus data inti karyawan secara fisik — tindak lanjutnya
  penonaktifan/anonimisasi manual oleh Admin HR di luar sistem;
  tabel ini hanya mencatat prosesnya.
- **Cabang ringan (migrasi 018).** Master data cabang (CRUD
  Admin HR di halaman Parameter) + `karyawan.cabang_id` +
  pemilih & filter di halaman Karyawan + hitungan per cabang di
  dashboard. **Batas jelas: ini BUKAN multi-tenant** — tidak ada
  isolasi data antar cabang dan tidak ada perubahan otorisasi;
  semua peran tetap melihat semua cabang. Multi-tenant tetap
  keputusan pending user.
- **Seed testing tambahan:** referensi pesangon lengkap; 2 cabang
  (Kantor Pusat Jakarta & Cabang Jambi) + karyawan contoh terbagi
  menurut provinsinya; jadwal THR tahun berjalan (RENCANA) dengan
  penerima terhitung; 1 catatan pesangon contoh (RENCANA);
  2 pelatihan contoh (sertifikat Dewi berlaku s.d. ±45 hari →
  MENDEKATI_KEDALUWARSA); 1 permintaan PDP contoh (MENUNGGU).

## Absensi Online — Foto + GPS (ronde 2026-12-09 malam, migrasi 023)

Detail teknis: PENJELASAN_KODE.md §18. Skenario uji manual:
PANDUAN_TESTING_LOKAL.md §16.

- **Absen masuk & keluar dari perangkat karyawan sendiri.**
  Endpoint self-service `POST /absensi/masuk-online` &
  `POST /absensi/keluar-online` (multipart: foto + koordinat
  opsional), khusus peran **Karyawan** dan selalu untuk karyawan
  yang tertaut ke akun pemanggil — `karyawan_id` dari klien
  diabaikan. Admin HR/Manajer tetap memakai pencatatan manual.
- **Foto wajib dari kamera.** Validasi sama seperti dokumen:
  magic bytes JPEG/PNG saja, maks 5 MB (selain itu 415, terlalu
  besar 413); disimpan `uploads/absensi/<uuid>.<ekst>` dan path
  relatifnya di kolom baru `absensi.foto_masuk`/`foto_keluar`
  (migrasi 023). Foto **bukan** dokumen — tidak tampil di Arsip
  Dokumen. Duplikat masuk/keluar di hari yang sama → **409**;
  keluar sebelum masuk → 404; baris kosong (mis. Alpa) diisi,
  baris Izin/Dinas → 409. Keterlambatan, snapshot jadwal, lembur,
  dan karyawan Nonaktif memakai aturan yang sudah ada.
- **GPS memakai penanda lokasi yang ada** (parameter `kantor.*`):
  koordinat dikirim → DALAM_RADIUS/LUAR_RADIUS; tidak dikirim →
  TANPA_LOKASI dan absensi tetap diterima.
- **Foto hanya bisa dibuka yang berhak**: pemilik, atasan
  langsung, Admin HR, Manajer lewat
  `GET /absensi/:id/foto/masuk|keluar` (karyawan lain → 403).
  Rekap absensi menampilkan thumbnail foto (klik = ukuran penuh)
  dan tautan Google Maps dari koordinat snapshot.
- **Parameter baru `absensi.foto_wajib`** (kelompok Lainnya,
  bawaan aktif): bila dimatikan Admin HR, endpoint online
  menerima absensi tanpa foto (perangkat tanpa kamera).
- **Panel web untuk Karyawan**: status hari ini + tombol besar
  ABSEN MASUK/KELUAR yang membuka kamera perangkat
  (getUserMedia → pratinjau → ambil foto → kirim) dan status GPS.
  Kamera ditolak → pesan jelas + jalur darurat pencatatan manual
  oleh HR. Catatan konteks aman (localhost/HTTPS) ada di
  PANDUAN §16.

## Verifikasi ronde absensi online foto + GPS (2026-12-09 malam, migrasi 023)

- **cargo test SQLite: 36/36 unit + 42/42 integrasi hijau**
  (39 integrasi lama tetap hijau + 3 baru:
  `absensi_online_alur_penuh_foto_dan_gps`,
  `absensi_online_validasi_penolakan_dan_atasan`,
  `absensi_online_saat_foto_tidak_wajib` — mencakup foto JPEG/PNG
  tersimpan & byte identik saat diambil, 415 bukan gambar, 400
  tanpa foto saat wajib, 409 duplikat masuk/keluar, 404 keluar
  sebelum masuk, 403 Admin memakai endpoint online, 403 karyawan
  lain membuka foto, atasan boleh, Nonaktif 400, LUAR_RADIUS,
  TANPA_LOKASI, `karyawan_id` klien diabaikan, parameter
  `absensi.foto_wajib=0` menerima tanpa foto).
- **cargo test MySQL 8.0.44: 36/36 unit + 42/42 integrasi hijau**
  (exit 0; biner integrasi 3.115 detik). Satu run pertama hilang
  karena restart runtime VM (hasil tak tersimpan) — suite
  dijalankan ulang penuh dengan keluaran ke berkas log.
- **Migrasi 023 teruji dua arah:** dari DB kosong (001→023 kedua
  dialek, lewat seluruh suite) dan **upgrade DB berpenduduk**:
  karsa_db (022, 105 absensi, 16 karyawan, 3 pengguna) naik ke
  023 — data lama utuh, kolom foto NULL di semua baris lama,
  parameter `absensi.foto_wajib=1` terseed.
- **E2E curl di MySQL: 17/17 PASS** — login admin & karyawan,
  parameter kantor diaktifkan, masuk-online (foto + koordinat
  dekat → DALAM_RADIUS), foto diambil Admin (200, byte identik),
  karyawan lain 403, duplikat 409, keluar-online lengkap, baris
  absensi hari ini utuh.
- **npm run build: 27 rute.** **Uji browser lokal 16/16 PASS,
  0 error konsol aplikasi** (Chromium + CDP, kamera palsu
  `--use-fake-device-for-media-stream` + override geolocation):
  login Karyawan → panel absensi online → pratinjau kamera →
  "Lokasi didapat" → ambil foto → kirim → "Absen masuk tercatat
  … lokasi: Dalam Radius", status hari ini berubah, thumbnail
  foto tampil di rekap; baris DB terverifikasi DALAM_RADIUS
  dengan koordinat override & path foto terisi. Satu-satunya
  bunyi konsol adalah kegagalan memuat Google Fonts lewat proxy
  sandbox VM (ERR_TUNNEL_CONNECTION_FAILED) — batas lingkungan
  yang sama seperti ronde sebelumnya, bukan error aplikasi.
  Catatan lingkungan uji: izin geolocation Chromium build ini
  menolak grant CDP, jadi izin ditanam lewat preferensi profil
  uji; di perangkat nyata izin diminta browser seperti biasa.

## Aturan Lembur & Rekap Absensi (ronde 2026-12-10, migrasi 024)

Detail teknis: PENJELASAN_KODE.md §19. Skenario uji manual:
PANDUAN_TESTING_LOKAL.md §17.

- **Mode kebijakan lembur** (parameter berversi `lembur.mode`,
  kelompok Lembur, jenis KEBIJAKAN): **PENGAJUAN** (bawaan —
  perilaku lama, pengajuan karyawan), **PERINTAH** (pengajuan
  wajib menautkan perintah lembur/SPL aktif untuk karyawan &
  tanggal yang sama; tanpa perintah → 400 "tidak ada perintah
  lembur (SPL)…"), **HIBRIDA** (perintah opsional, divalidasi bila
  ditautkan). Dasar: PP 35/2021 Pasal 28 — lembur atas perintah
  pengusaha & persetujuan pekerja; mode adalah pilihan alur
  perusahaan.
- **Perintah Lembur (SPL digital)**: tabel `perintah_lembur`
  (karyawan, tanggal, jam rencana, tugas, pembuat + snapshot nama,
  status AKTIF/TERPAKAI/DIBATALKAN). Dibuat oleh Admin HR, Manajer,
  atau atasan langsung karyawan; dibatalkan lewat perubahan status
  (bukan hapus). Perintah menjadi **TERPAKAI** saat pengajuan yang
  menautkannya mencapai status final (Disetujui/Ditolak/Dibatalkan).
  Endpoint: `GET/POST /perintah-lembur`,
  `PUT /perintah-lembur/:id/status`.
- **Realisasi & durasi dibayar**: kolom `realisasi_mulai/selesai`
  pada lembur (diisi pemilik pengajuan atau atasan langsungnya
  lewat `PUT /lembur/:id/realisasi` selama pengajuan masih
  menunggu, atau langsung saat pengajuan dibuat). Aturan bayar:
  `dibayar = min(realisasi bila ada, rencana)` → di bawah
  `lembur.minimum_menit` (bawaan 0) menjadi 0 → dibulatkan ke
  bawah ke kelipatan `lembur.pembulatan_menit` (bawaan 1).
  `durasi_rencana_menit`, `durasi_realisasi_menit`,
  `durasi_dibayar_menit` tersimpan di baris lembur; hitungan upah
  snapshot (segmen Kepmenaker) & integrasi payroll memakai durasi
  dibayar. Persetujuan final menghitung ulang dari realisasi
  terakhir.
- **Batas jam ditegakkan saat pengajuan/perintah dibuat**: total
  durasi dibayar hari itu (status menunggu + disetujui) + durasi
  baru melebihi `lembur.maks_jam_hari` (bawaan 4, PP 35/2021
  Pasal 26) → 400; mingguan (Senin–Minggu) melebihi
  `lembur.maks_jam_minggu` (bawaan 18) → 400. Pesan error menyebut
  batasnya. **Catatan ruang lingkup:** Pasal 26 ayat (1) sendiri
  mengecualikan hari istirahat/libur resmi dari batas ini, jadi
  penegakan hanya berlaku untuk lembur jenis HARI_KERJA (pola
  HARI_LIBUR Kepmenaker berjalan 9–11 jam); untuk baris menunggu,
  peringatan persetujuan kini juga hanya menghitung HARI_KERJA.
- **Flag hari libur**: `hari_libur.lembur_berlaku` (bawaan true).
  Tanggal lembur yang merupakan hari libur aktif dengan flag false
  → 400 di semua mode ("…ditetapkan perusahaan sebagai bukan hari
  lembur"). Admin HR/Manajer mengubahnya dari halaman Kalender
  (kolom Lembur) atau `PUT /kalender/libur/:id/lembur-berlaku`.
- **Batas hari pengajuan** `lembur.batas_hari_pengajuan` (bawaan
  0 = tanpa batas): tanggal lembur yang sudah lewat lebih dari N
  hari dari hari ini → 400.
- **Seed contoh ronde ini**: 1 perintah lembur AKTIF untuk **Dewi
  Lestari** pada tanggal dekat (hari seed + 3, dibuat atas nama
  manajer/Budi) dan 1 hari libur contoh dengan
  `lembur_berlaku = false`: **Cuti Bersama Hari Raya Natal
  2026-12-24** — keduanya contoh yang dapat diubah/dibatalkan dari
  UI (flag libur diterapkan satu kali oleh seed; perubahan Admin
  HR sesudahnya tidak ditimpa).
- **Rekap Absensi periode**: `GET /absensi/rekap-periode?dari=&sampai=`
  (rentang maks 366 hari) per karyawan: jumlah hadir/terlambat/
  alpa/izin/dinas, **total menit terlambat + rincian tanggal &
  menitnya**, daftar tanggal alpa; terurut menit terlambat
  terbesar dulu. Menit terlambat = jam masuk aktual − (jam mulai
  snapshot jadwal + **toleransi snapshot** `jadwal_toleransi_snapshot`
  yang kini disimpan di baris absensi sejak migrasi 024; baris
  lama tanpa snapshot toleransi dihitung toleransi 0). Peran
  Karyawan hanya menerima barisnya sendiri. Ekspor CSV:
  `GET /absensi/rekap-periode/ekspor` (tanggal digabung "; ").
  Halaman web **Rekap Absensi** (menu di bawah Absensi): pemilih
  periode (bawaan bulan berjalan), baris dapat diperluas, format
  durasi "1 jam 5 menit"/"45 menit". Rekap mingguan lama
  (`GET /absensi/rekap`) tidak berubah.

## Verifikasi ronde aturan lembur & rekap absensi (2026-12-10, migrasi 024)

- **cargo test SQLite: 39/39 unit + 46/46 integrasi hijau** (42
  integrasi lama tetap hijau + 4 baru:
  `aturan_lembur_mode_perintah_dan_spl`,
  `aturan_lembur_realisasi_minimum_pembulatan`,
  `aturan_lembur_batas_jam_libur_dan_pengajuan`,
  `rekap_absensi_periode_telat_dan_alpa` — mencakup mode PERINTAH
  tanpa perintah 400 & dengan perintah lolos lalu TERPAKAI setelah
  final, taut otomatis perintah contoh Dewi, realisasi 2 jam dari
  rencana 3 jam dibayar 120 menit/Rp175.000, realisasi 4 jam
  dibatasi 180 menit/Rp275.000, pembulatan 30: 74→60 menit,
  minimum 30: 20→0 menit, batas harian 4 jam & mingguan 18 jam
  400, lembur libur 9 jam tetap lolos, flag Natal 400 lalu lolos
  setelah flag diubah, batas pengajuan 3 hari: 5 hari lalu 400,
  rekap persis 2× telat (15+45=60 menit) + 2 alpa bertanggal tepat,
  CSV ekspor, peran Karyawan hanya barisnya sendiri, rekap
  mingguan lama utuh).
- **cargo test MySQL 8.0.44: 39/39 unit + 46/46 integrasi hijau**
  (suite yang sama; biner integrasi 2.397 detik di VM ini —
  lambat karena fsync DDL/seed per test; selama run, durability
  InnoDB sempat dilonggarkan di level GLOBAL server uji lalu
  dikembalikan ke bawaan).
- **Migrasi 024 teruji dua arah:** dari DB kosong (001→024 kedua
  dialek, lewat seluruh suite) dan **upgrade DB berpenduduk**:
  karsa_db (023: 16 karyawan, 105 absensi, 3 pengguna, 2 lembur)
  naik ke 024 — data lama utuh (karyawan/absensi/pengguna sama;
  2 baris lembur lama durasi barunya NULL; 105 absensi lama
  snapshot toleransinya NULL = dihitung 0 oleh rekap), parameter
  kebijakan baru terseed, 1 perintah contoh Dewi AKTIF, flag
  2026-12-24 = false.
- **E2E curl di MySQL: 24/24 PASS** — parameter bawaan, mode
  PERINTAH (tanpa SPL 400 → buat SPL → tertaut → realisasi 2 jam
  Rp175.000 → final → TERPAKAI), flag Natal (400 → ubah flag →
  pengajuan tertaut diterima), rekap periode (Rani 27 menit,
  urutan menurun, Karyawan hanya baris sendiri, CSV, rentang
  terbalik 400).
- **Uji browser lokal: 20/20 PASS, 0 error konsol aplikasi** —
  login Admin, kartu Perintah Lembur + perintah contoh Dewi
  AKTIF, pengajuan E2E tertaut "SPL #" dengan "Dibayar 120 mnt",
  perintah TERPAKAI, kolom Lembur di Kalender + label baris
  2026-12-24, halaman Rekap Absensi (Rani "27 menit", chip
  Telat ×1, expand rincian tanggal telat, tombol ekspor CSV).
  Frontend `npm run build` lolos (rute baru `/rekap-absensi`).
- **Keputusan ruang lingkup yang disengaja:** batas jam Pasal 26
  hanya ditegakkan untuk lembur HARI_KERJA (ayat (2)
  mengecualikan hari istirahat/libur resmi; pola Kepmenaker
  HARI_LIBUR 9–11 jam) — terdokumentasi di PENJELASAN_KODE §19E.

## Verifikasi ronde pelengkapan + perluasan (2026-12-09, migrasi 013–022)

- **cargo test SQLite: 36/36 unit + 39/39 integrasi hijau**
  (28 unit + 23 integrasi lama tetap hijau; +8 unit & +16
  integrasi baru untuk modul 013–022, termasuk kriteria: THR
  prorata 8 bulan × Rp8 jt = Rp5.333.333; pesangon batas tabel
  PP 35/2021 & contoh 63 bulan = Rp64 jt; kasbon terpotong tepat
  & regenerate tidak ganda; klaim non-pajak sekali; impor campuran;
  rekap cocok Contoh 1; self-service 403; lokasi LUAR_RADIUS/
  TANPA_LOKASI).
- **cargo test MySQL 8.0.44: 39/39 integrasi hijau** (exit 0,
  termasuk unit; biner integrasi 2.996 detik).
- **Uji upgrade DB berpenduduk:** biner baru di atas salinan DB
  lama (12 migrasi) → migrasi naik ke **17** lalu **22**, data lama
  utuh (16 karyawan, 3 pengguna, 105 absensi, 5 cuti), seed
  pelengkap kedua ronde terisi di DB hasil upgrade.
- **E2E curl di MySQL: 10/10 (ronde A–I) + 11/11 (ronde J–M) PASS**
  — klaim→payroll, kasbon→payroll, impor, audit, THR→payroll
  (bruto 13.400.533), pesangon, pelatihan, PDP, cabang.
- **npm run build: 27 rute.** Uji browser lokal (Chromium +
  puppeteer): **21/21 langkah (A–I) + 14/14 langkah (J–M) PASS,
  0 error konsol aplikasi.**

## Verifikasi (VM agent, oleh koordinator)

- **Ronde pengembangan Indonesia — parameter, payroll resmi, lembur,
  kalender & cuti, kontrak, persetujuan berjenjang (2026-12-08):**
  `cargo test` **23/23 tes integrasi + 28/28 unit hijau di MySQL
  8.0.44 DAN di SQLite** (suite sama; 8 tes baru per modul +
  penyesuaian alur berjenjang pada tes cuti/perjalanan/snapshot —
  termasuk dua kriteria angka payroll & rekonsiliasi Desember
  Rp423.212 sebagai tes otomatis). Migrasi **007–012 teruji dari DB
  kosong (001→012) di kedua dialek** lewat suite, dan sebagai
  **upgrade di database berpenduduk**: DB dibangun biner lama
  (@13daf55, migrasi 001–006, 16 karyawan, 14 payroll rumus lama,
  5 cuti) lalu dijalankan biner baru — 001–012 tercatat, karyawan &
  total payroll lama **utuh persis** (Rp121.292.500), payroll lama
  ter-backfill rincian penjelas, jenis cuti lama terpetakan
  (Tahunan→TAHUNAN, Izin Sakit→SAKIT, Cuti Pribadi→LAINNYA), status
  Menunggu → MENUNGGU_ATASAN (ber-atasan), saldo cuti lama
  terkonsumsi satu kali. **E2E curl di MySQL 9/9 kelompok assertion**
  (payroll Nur = Contoh 1 persis; ubah parameter Kes 1%→2% →
  payroll periode baru berubah Kes Rp160.000/bersih Rp7.478.992 &
  slip periode sebelumnya tidak berubah; lembur Dewi dua tingkat →
  masuk payroll Rp192.196; cuti 13 hari kerja > saldo → 400).
  Uji browser lokal **16/16 PASS, 0 error konsol aplikasi** (login →
  Parameter: peringatan menyimpang tampil & ubah nilai via UI →
  Payroll: buka slip Nur → Lembur: lencana Masuk Payroll → Kalender:
  master cuti & libur Natal → Kontrak: lencana H-* → Cuti: pemilih
  jenis dari master). Frontend `npm run build` lolos (20 rute).
  Keadaan akhir: `karsa_db` di-drop & di-seed ulang murni oleh biner
  baru (migrasi penuh 001–012, payroll 0, seed testing lengkap),
  folder `uploads/` kosong, semua server dimatikan. Commit lokal
  saja — **belum di-push** (menunggu perintah user).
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

- **Ronde 2026-12-09 (migrasi 013–017):** angka UMP/UMK 2026 adalah
  data master yang dapat diubah Admin HR — ketepatan hukumnya
  mengikuti SK Gubernur masing-masing provinsi (lihat sumber &
  tanggal akses di seksi Pelengkapan SDM); rekap PPh tahunan adalah
  rekap internal menyerupai 1721-A1, **bukan** formulir/e-Bupot DJP;
  lokasi check-in bersifat penanda informatif (tidak pernah menolak
  absensi) dan ketepatannya bergantung GPS perangkat; audit log
  tidak memblokir aksi utama bila penulisannya gagal (keputusan
  disengaja, terdokumentasi di PENJELASAN_KODE.md §16).
- **Docker Compose belum dijalankan di VM agent** (tidak ada runtime
  kontainer terverifikasi di sini) — compose ditulis untuk laptop/VPS user,
  sekarang dengan api yang benar-benar membaca `DATABASE_URL` MySQL.
- **PPh 21 kini perhitungan resmi berbasis TER** (PP 58/2023/PMK
  168/2023) sejak ronde 2026-12-08 — menggantikan perhitungan contoh
  lama. Tabel TER berasal dari transkripsi publik lampiran resmi dan
  terverifikasi silang terhadap lapisan yang terdokumentasi di
  proyek ini; **verifikasi konsultan pajak tetap wajib** sebelum
  payroll produksi. Batas lain: rekonsiliasi Desember hanya memakai
  baris payroll tahun berjalan yang tersimpan di sistem ini.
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
