# PANDUAN TESTING LOKAL — KARSA SDM

Panduan menjalankan KARSA SDM di laptop Anda sendiri untuk mencoba
semua modul, termasuk modul pengembangan Indonesia (Pengaturan
Parameter, Payroll Resmi TER, Lembur, Kalender & Cuti Indonesia,
Kontrak Kerja, Persetujuan Berjenjang).

Ada dua jalur:

- **Jalur A — Docker Compose** (paling ringkas bila Docker tersedia).
- **Jalur B — Manual** (Rust + Node + MySQL terpasang sendiri).
  **Jalur inilah yang terverifikasi di VM agent** (migrasi, seluruh
  test otomatis, E2E, dan uji browser dijalankan dengan cara ini).
  Jujur dicatat: berkas `docker-compose.yml` **belum pernah
  dijalankan di VM agent** karena di sana tidak ada runtime
  kontainer — silakan laporkan bila ada kendala di laptop Anda.

---

## Jalur A — Docker Compose

Prasyarat: Docker Desktop / Docker Engine + Compose v2.

```bash
cd karsa-sdm
docker compose up --build
```

- Web: http://localhost:3000
- API: http://localhost:8080/api
- MySQL di port 3306 (database `karsa_db` dibuat otomatis).
- Kredensial bawaan compose adalah **placeholder dev**
  (`root_dev_ganti_ini`, `karsa_dev_ganti_ini`, JWT
  `ganti-dengan-secret-acak`). Untuk pemakaian nyata, buat berkas
  `.env` di samping `docker-compose.yml` berisi
  `MYSQL_ROOT_PASSWORD=...`, `MYSQL_PASSWORD=...`, `JWT_SECRET=...`
  dengan nilai acak Anda sendiri.
- Data persisten di volume `mysql-data`; berkas unggahan dokumen di
  volume `uploads-data`. `docker compose down` tidak menghapus data;
  `docker compose down -v` menghapus semuanya.

## Jalur B — Manual (terverifikasi)

Prasyarat:

- **MySQL 8** berjalan lokal (atau MariaDB 10.6+ — dialek yang sama;
  yang terverifikasi adalah MySQL 8.0.44).
- **Rust** (stable, via https://rustup.rs) untuk backend.
- **Node.js 20+** untuk web.

### 1. Siapkan database

```sql
CREATE DATABASE karsa_db CHARACTER SET utf8mb4;
CREATE USER 'karsa'@'localhost' IDENTIFIED BY 'password-anda';
GRANT ALL PRIVILEGES ON karsa_db.* TO 'karsa'@'localhost';
```

### 2. Backend (terminal 1)

```bash
cd karsa-sdm/backend
cp .env.example .env   # lalu edit DATABASE_URL & JWT_SECRET
cargo run
```

Isi `.env` minimal:

```
DATABASE_URL=mysql://karsa:password-anda@127.0.0.1:3306/karsa_db
JWT_SECRET=ganti-dengan-string-acak-panjang
PORT=8080
```

Saat pertama jalan, backend **menjalankan migrasi 001–012 secara
otomatis** dan mengisi seed (16 karyawan contoh, parameter bawaan,
tabel pajak, master cuti, hari libur 2026, kontrak & lembur contoh).
API siap di http://localhost:8080/api.

Opsi tanpa MySQL (dev cepat): pakai SQLite —
`DATABASE_URL=sqlite://karsa.db?mode=rwc cargo run`.

### 3. Web (terminal 2)

```bash
cd karsa-sdm/web
npm install
npm run build
npm run start -- -p 3000
```

Buka http://localhost:3000. (Mode dev `npm run dev` juga bisa.)

## Akun seed

| Peran | Email | Sandi |
|---|---|---|
| Admin HR | `admin@karsa.id` | `admin123` |
| Manajer | `manajer@karsa.id` | `manajer123` |
| Karyawan | `karyawan@karsa.id` | `karyawan123` |

**WAJIB diganti** (termasuk `JWT_SECRET`) sebelum pemakaian nyata.
Akun baru hanya dibuat Admin HR dari halaman **Pengguna** — tidak
ada pendaftaran mandiri.

## Skenario testing yang disarankan

### 1. Pengaturan Parameter (menu Parameter — khusus Admin HR)

1. Buka **Parameter**: 32 parameter dalam 5 kelompok (BPJS Kesehatan,
   BPJS Ketenagakerjaan, Pajak, Lembur, Lainnya), masing-masing
   berlabel REGULASI/KEBIJAKAN.
2. Ubah *BPJS Kesehatan — iuran karyawan* dari `1` menjadi `2`
   (isi alasan, mis. "uji coba"). Baris itu kini berpenanda
   **Menyimpang dari regulasi**.
3. Buka **Riwayat**: versi lama (1%) dan versi baru (2%) tercatat
   berdampingan — versi tidak pernah ditimpa.
4. Klik **Kembalikan ke Regulasi** untuk mengembalikan ke 1%.
5. Coba login sebagai Manajer: menu Parameter tidak tampil, dan API
   menolak perubahan (403).

### 2. Payroll resmi & slip gaji

1. Buka **Payroll**, pilih periode bulan ini, klik **Generate**.
2. Cari **Nur Hidayah** (pokok Rp8.000.000, TK/0): PPh 21 harus
   **Rp121.008** dan gaji bersih **Rp7.558.992** (Contoh 1 dokumen
   rancangan).
3. Klik **Slip** pada barisnya: rincian lengkap (bruto pajak
   Rp8.067.200 termasuk premi JKK/JKM perusahaan, tarif TER A 1,5%,
   snapshot versi parameter). Tombol **Cetak** memakai dialog cetak
   browser (`window.print`) — simpan sebagai PDF dari sana.
4. **Uji snapshot**: ubah parameter seperti skenario 1 (berlaku mulai
   bulan depan), generate payroll bulan depan — slip bulan depan
   berubah mengikuti parameter baru, tetapi slip bulan ini **tidak
   berubah** saat dibuka kembali.
5. Tombol ekspor **Register / PPh 21 / BPJS** mengunduh CSV periode
   terpilih.
6. Komponen gaji: di halaman **Karyawan → Ubah**, seksi *Komponen
   Gaji* — tugaskan *Tunjangan Jabatan* (10% dari pokok) ke karyawan
   berstatus PTKP K/1 berpoko Rp15.000.000 (contoh: buat karyawan
   baru), lalu generate: PPh **Rp1.164.702**, bersih
   **Rp14.774.435** (Contoh 2 dokumen dengan plafon JP terbaru
   Rp11.086.300).

### 3. Lembur

1. Buka **Lembur**, buat pengajuan untuk **Dewi Lestari** (dia punya
   atasan, Budi): status awal **Menunggu Atasan**.
2. Login sebagai Manajer (Budi) dan setujui → status menjadi
   **Menunggu HR**. Login Admin HR dan setujui → **Disetujui**.
3. Generate payroll bulan yang sama: upah lembur otomatis masuk
   sebagai penghasilan Dewi dan pengajuannya berpenanda
   *Masuk Payroll*.
4. Hitung contoh: upah sebulan Rp8.650.000 → upah sejam tepat
   Rp50.000; lembur hari kerja 3 jam = Rp275.000.

### 4. Kalender & saldo cuti

1. Buka **Kalender**: hari libur nasional + cuti bersama 2026
   (25 hari) dan master 16 jenis cuti. Tambah hari libur khusus
   (Admin HR/Manajer).
2. Buka **Cuti**, ajukan *Cuti Tahunan* untuk seorang karyawan:
   sisa saldo jenis itu tampil di formulir.
3. Ajukan cuti tahunan **13 hari kerja** untuk karyawan bersaldo 12:
   pengajuan **ditolak (400)** dengan pesan saldo tidak mencukupi.
4. Setujui pengajuan 3 hari sampai final: saldo terpakai bertambah 3.

### 5. Kontrak kerja

1. Buka **Kontrak**: kontrak contoh Dewi berakhir ±2 minggu dari
   seed — berpenanda **H-30**; dashboard juga menampilkan widget
   *Kontrak Akan Berakhir*.
2. Buat kontrak PKWT 12 bulan untuk karyawan berpoko Rp6.000.000:
   estimasi kompensasi tampil Rp6.000.000. Klik **Selesaikan** —
   kompensasi terhitung tersimpan.
3. Klik **Perpanjang** pada kontrak berjalan: baris baru tertaut
   dibuat, baris lama berstatus *Diperpanjang*.

### 6. Persetujuan berjenjang (umum)

- Pengajuan karyawan **tanpa atasan** langsung berstatus
  *Menunggu HR*; **dengan atasan** mulai di *Menunggu Atasan*.
- Status akhir (**Disetujui/Ditolak**) bersifat final — tidak bisa
  diubah lagi lewat API.
- Aturan lama tetap berlaku: cuti sakit > 1 hari tidak bisa disetujui
  final sebelum lampiran Surat Dokter/Bukti Lainnya diunggah.

### 7. Komponen gaji — edit definisi (ronde 2026-12-09)

- Buka Karyawan → Edit karyawan yang punya komponen (mis. Bambang)
  → panel Komponen Gaji: klik **Edit** pada definisi → ubah nilai
  bawaan/kena pajak → Simpan. Generate payroll periode BARU:
  hasilnya mengikuti definisi baru; slip periode lama tidak berubah.

### 8. Gender & cuti khusus gender

- Edit karyawan: kolom Jenis Kelamin (L/P) terisi untuk semua
  karyawan contoh. Ajukan **Cuti Melahirkan** untuk karyawan L
  (mis. Budi) → ditolak **400**. Untuk karyawan P (mis. Dewi) →
  diterima seperti biasa.

### 9. UMP/UMK & peringatan

- Halaman Parameter (Admin HR) → seksi Upah Minimum: 17 baris 2026
  terseed. Sumber angka: kompilasi Kemnaker/Kompas atas SK Gubernur
  (DKI Kepgub 1142/2025; Jambi SK Gub 1153/2025; UMK Kota Jambi
  SK Gub 1201/KEP.GUB/DISNAKERTRANS-3.3/2025), diakses 2026-12-09.
- Daftar Karyawan: **Eko Purnomo** (Jakarta, Rp5,2 jt < UMP DKI
  Rp5.729.876) ber-lencana "di bawah UMK"; dashboard menampilkan
  hitungan "Di Bawah Upah Minimum" ≥ 1. Turunkan gaji seorang
  karyawan Jambi di bawah Rp3.471.497 → lencana muncul juga.

### 10. Riwayat karier & SP

- Edit Budi → panel Riwayat Karier memuat contoh PROMOSI
  (dari "Senior Developer"); tambah baris PERUBAHAN_GAJI.
- Edit Dedi → panel Surat Peringatan memuat SP1 contoh berstatus
  AKTIF; dashboard kartu "SP Aktif" ≥ 1. Cabut SP → hilang dari
  daftar aktif (baris tidak terhapus fisik).

### 11. Klaim & kasbon

- Halaman **Klaim & Kasbon**: ada klaim contoh menunggu (Andi,
  Kesehatan Rp450 rb) & klaim disetujui (Dewi, Transportasi
  Rp250 rb, belum masuk payroll). Setujui klaim Andi dari UI.
- Generate payroll bulan berjalan → slip Dewi memuat baris
  "Klaim Transportasi" +Rp250.000 sebagai penghasilan non-pajak
  (PPh tidak berubah); klaim ter-flag masuk payroll.
- Tab Kasbon: kasbon Siti Rp1,2 jt cicilan Rp300 rb; setelah
  generate, sisa berkurang tepat Rp300 rb; generate ulang periode
  sama menghitung ulang baris "Proses" — potongan tetap tepat
  Rp300 rb (tidak ganda, tidak hilang).
- Klaim yang baru disetujui SETELAH payroll bulannya digenerate:
  generate ulang bulan itu (baris masih "Proses") → klaim masuk
  slip; setelah baris ditandai "Terbayar", generate ulang tidak
  mengubahnya lagi.

### 12. Audit, impor, rekap, slip saya, lokasi

- **Audit** (Admin HR): lakukan ubah parameter → baris UBAH muncul
  di /audit dengan ringkasan nilai lama→baru. Login sebagai Manajer
  → menu Audit tidak ada.
- **Impor**: Karyawan → Impor CSV → unduh template, isi 1 baris
  valid + 1 baris email rusak → laporan menunjukkan 1 berhasil,
  1 gagal dengan nomor baris & alasan; baris valid tersimpan.
- **Rekap Pajak**: generate payroll 12 bulan untuk satu karyawan
  TK/0 Rp8 jt (atau pakai data yang ada) → /rekap-pajak: total
  bruto Rp96.806.400, PPh terutang = dibayar Rp1.754.300, selisih 0,
  sumber "Rekonsiliasi Desember"; ekspor CSV terunduh.
- **Slip Saya**: login karyawan@karsa.id → menu Slip Saya hanya
  memuat slip Dewi; mengajukan cuti untuk karyawan lain lewat API
  → 403.
- **Lokasi**: Parameter → atur kantor.lat/long (mis. koordinat
  kantor) & radius 200 (perubahan parameter butuh alasan) →
  check-in dari browser ber-GPS: penanda DALAM/LUAR_RADIUS tampil
  di rekap Absensi; tolak izin lokasi → check-in tetap berhasil
  TANPA_LOKASI. Kembalikan radius ke 0 untuk mematikan fitur.

### 13. THR (ronde perluasan 2026-12-09)

- Halaman **THR**: jadwal tahun berjalan (RENCANA, bayar 20 Maret)
  sudah terseed dengan penerima terhitung. Klik "Penerima" →
  periksa masa kerja & nominal tiap karyawan.
- Uji prorata: buat karyawan baru tanggal masuk tepat 8 bulan
  sebelum tanggal bayar, gaji Rp8 jt → buat jadwal tahun lain →
  nominalnya **Rp5.333.333** (8/12 × 8 jt).
- Tandai Terbayar → generate payroll bulan tanggal bayar → slip
  memuat baris "THR <tahun>" dan bruto pajak naik sebesar THR
  (kena pajak).

### 14. Pesangon

- Halaman **Pesangon**: tabel referensi PP 35/2021 tampil
  (pesangon 1–9 bulan, UPMK 2–10 bulan, 14 alasan + pengali).
- Kalkulator: pilih karyawan masuk ±5 tahun lalu, alasan
  "Perusahaan tutup bukan karena kerugian", tanggal PHK hari ini
  → pratinjau menampilkan bulan & nominal per komponen; Simpan →
  catatan RENCANA muncul; Tandai Terbayar.
- Ada 1 catatan contoh (RENCANA) untuk Dedi dari seed.

### 15. Pelatihan, PDP, cabang

- **Pelatihan**: sertifikat contoh Dewi berstatus "Mendekati
  Kedaluwarsa" (≤ 60 hari) dan muncul di widget dashboard; tambah
  pelatihan dengan berlaku_sampai kemarin → status Kedaluwarsa.
  Klik "Sertifikat" → unggah PDF sertifikat → tersimpan.
- **PDP**: menu Audit → tab "Permintaan PDP": ada contoh
  MENUNGGU; catat permintaan PENGHAPUSAN → Proses → Selesai:
  tanggal selesai & penangan terisi, dan data karyawan terkait
  TIDAK terhapus (sesuai catatan di halaman).
- **Cabang**: Parameter → seksi Cabang (Kantor Pusat & Cabang
  Jambi terseed); Karyawan → filter Cabang menyaring daftar;
  dashboard menampilkan hitungan per cabang. Semua peran tetap
  melihat semua cabang (bukan isolasi data).

### 16. Absensi online — foto + GPS (migrasi 023)

> **Syarat browser:** kamera (`getUserMedia`) dan geolocation
> hanya bekerja di **konteks aman** — `https://` atau
> `http://localhost`. Membuka web dari HP lewat alamat IP LAN
> (mis. `http://192.168.1.10:3000`) tanpa HTTPS akan membuat
> browser **memblokir kamera & GPS**; panel menampilkan pesan
> bahwa foto wajib dan mengarahkan ke pencatatan manual oleh HR.
> Untuk uji dari HP, gunakan tunnel/domain HTTPS atau jalankan
> di laptop yang sama (localhost).

1. Login sebagai **karyawan@karsa.id** → menu **Absensi**: panel
   "Absensi Online — Foto & GPS" tampil (bukan lagi kartu
   pencatatan manual). Status awal hari ini: baris seed hari ini
   berstatus Alpa tanpa jam masuk, jadi tombol **ABSEN MASUK**
   aktif dan absen online akan mengisi baris itu.
2. Klik **ABSEN MASUK** → izinkan kamera & lokasi: pratinjau
   kamera tampil, status GPS berubah "Lokasi didapat" (atau
   "gagal/ditolak" — absensi tetap bisa lanjut). Klik
   **Ambil Foto** → pratinjau foto → **Kirim Absen Masuk**:
   ringkasan menunjukkan jam, status (Hadir/Terlambat dari
   jadwal), dan penanda lokasi bila fitur lokasi aktif.
3. Klik **ABSEN KELUAR** → ulangi ambil foto → kirim: status
   hari ini berubah menjadi sudah masuk & keluar lengkap.
   Mengirim absen masuk/keluar dua kali ditolak server (409).
4. Sebagai **Admin HR**: tabel Rekap Absensi memuat thumbnail
   foto masuk & keluar pada baris hari ini — klik untuk ukuran
   penuh. Bila parameter lokasi kantor aktif, sel Lokasi juga
   punya tautan **🗺️ Peta** ke Google Maps.
5. Uji penanda lokasi: Parameter → atur `kantor.lat/long` ke
   koordinat kantor Anda & `kantor.radius_meter` 200 → absen
   online dari lokasi itu: penanda **Dalam Radius**; coba dari
   lokasi jauh (atau koordinat perangkat berbeda): **Luar
   Radius**. Tolak izin lokasi → **Tanpa Lokasi**, absensi tetap
   tercatat.
6. Uji foto tidak wajib: Parameter → `absensi.foto_wajib` ubah
   ke `0` (isi alasan) → login karyawan: panel menawarkan kirim
   tanpa foto; absensi diterima dan kolom foto kosong. Kembalikan
   ke `1` sesudahnya.
7. Foto absensi **tidak** muncul di Arsip Dokumen (menu Dokumen)
   — foto hanya hidup di baris absensi dan endpoint fotonya;
   karyawan lain yang mencoba membuka URL foto mendapat 403.

### 17. Aturan lembur & rekap absensi (migrasi 024)

1. Menu **Lembur** → kartu **Perintah Lembur (SPL)**: ada 1
   perintah contoh AKTIF untuk Dewi Lestari (dibuat Budi/manajer).
   Login Admin HR → **+ Buat Perintah** untuk karyawan lain,
   tanggal besok, 17:00–20:00, isi tugas → perintah tampil
   berstatus AKTIF. Tombol **Batalkan** mengubahnya menjadi
   DIBATALKAN (tidak terhapus).
2. Parameter → kelompok **Lembur** → `lembur.mode` ubah ke
   **PERINTAH** (pemilih tiga mode; isi alasan). Kembali ke
   Lembur → ajukan lembur untuk karyawan **tanpa** perintah pada
   tanggal itu → ditolak 400 "tidak ada perintah lembur (SPL)…".
   Ajukan untuk karyawan & tanggal yang punya perintah (pemilih
   SPL terisi) → diterima; setujui sampai final → perintah
   berstatus **TERPAKAI**. Kembalikan mode ke PENGAJUAN bila
   selesai menguji.
3. Realisasi: buat pengajuan rencana 3 jam (17:00–20:00). Login
   sebagai pemilik pengajuan (atau atasannya) → pada baris yang
   masih menunggu, isi realisasi 17:00–19:00 → **Simpan
   Realisasi** → rincian durasi menunjukkan "Dibayar 120 mnt" dan
   total upah berubah mengikuti 2 jam. Setujui final → upah tidak
   berubah lagi.
4. Parameter lembur lain: set `lembur.pembulatan_menit` = 30 →
   pengajuan 74 menit dibayar 60 menit. Set
   `lembur.minimum_menit` = 30 → pengajuan 20 menit dibayar 0
   (upah Rp0). Set `lembur.batas_hari_pengajuan` = 3 → pengajuan
   untuk 5 hari lalu ditolak 400. Kembalikan semuanya sesudahnya.
5. Batas jam: ajukan lembur hari kerja 3 jam untuk satu karyawan,
   lalu ajukan 2 jam lagi di tanggal yang sama → ditolak 400
   "melebihi batas per hari (4 jam…)". Lembur hari libur 9 jam
   tetap diterima (batas Pasal 26 hanya untuk hari kerja).
6. Menu **Kalender**: baris **Cuti Bersama Hari Raya Natal
   2026-12-24** berlabel Lembur **Tidak berlaku** (contoh seed).
   Ajukan lembur hari libur pada 2026-12-24 → ditolak 400
   "bukan hari lembur". Klik **Jadikan Hari Lembur** → pengajuan
   yang sama diterima.
7. Menu **Rekap Absensi**: periode bawaan bulan berjalan. Baris
   karyawan dengan keterlambatan menampilkan chip **Telat ×N**
   dan total seperti "1 jam 5 menit" / "45 menit". Klik tombol
   ▸ di kiri baris → rincian tanggal telat (dengan menitnya) dan
   tanggal alpa tampil. Ubah periode → angka mengikuti. Tombol
   **Ekspor CSV** mengunduh berkas yang isinya sama.
8. Login sebagai karyawan (karyawan@karsa.id) → menu Rekap
   Absensi hanya menampilkan baris Dewi Lestari sendiri.

## Menjalankan test otomatis (opsional)

```bash
cd karsa-sdm/backend
cargo test                      # SQLite (bawaan)
# Di MySQL (server jalan; user butuh hak membuat database karsa_test_%):
KARSA_TEST_BACKEND=mysql \
KARSA_TEST_MYSQL_BASE=mysql://karsa:password-anda@127.0.0.1:3306 \
  cargo test
# Setelah suite MySQL: DROP DATABASE untuk tiap karsa_test_% .
```

Hasil terverifikasi di VM agent (terbaru 2026-12-09, migrasi
023): **36 test unit + 42 test integrasi lulus di SQLite dan di
MySQL 8.0.44**, termasuk kedua kriteria angka payroll di atas,
rekonsiliasi Desember (PPh Rp423.212 untuk kasus Contoh 1
setahun penuh), dan 3 test absensi online foto + GPS (alur penuh,
validasi & penolakan, foto tidak wajib).

## Catatan kejujuran

- Tabel tarif TER A/B/C di-seed dari transkripsi publik Lampiran
  PP 58/2023 dan **terverifikasi silang terhadap semua lapisan yang
  terdokumentasi** di dokumen rancangan & file referensi regulasi
  proyek ini. Sebelum payroll dipakai produksi, **tetap wajib
  verifikasi konsultan pajak**.
- Bruto pajak mengikuti Contoh 1 & 2 dokumen rancangan: hanya premi
  **JKK/JKM perusahaan** yang menjadi penghasilan (PMK 168/2023
  Pasal 5 ayat (3)); premi BPJS Kesehatan perusahaan tidak
  dimasukkan — keputusan ini didokumentasikan di PENJELASAN_KODE.md.
- Hari libur 2026 adalah **data awal** dari SKB 3 Menteri yang dapat
  diubah Admin HR/Manajer dari halaman Kalender.
- Perhitungan PPh Desember memakai baris payroll tahun berjalan yang
  tersimpan di sistem ini; baris dari masa sebelum payroll resmi
  (perhitungan contoh lama) tidak ikut direkonsiliasi.
