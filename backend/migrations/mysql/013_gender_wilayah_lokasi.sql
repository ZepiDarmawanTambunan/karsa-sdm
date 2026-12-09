-- Migrasi berversi 013 (dialek MySQL 8): JENIS KELAMIN & WILAYAH
-- karyawan + LOKASI CHECK-IN absensi (ronde pelengkapan 2026-12-09).
-- karyawan.jenis_kelamin: 'L'/'P' (NULL = belum diisi) — dipakai
-- menegakkan khusus_gender pada master jenis cuti (migrasi 010,
-- sebelumnya hanya data). karyawan.provinsi + kabupaten_kota:
-- wilayah kerja untuk pencocokan upah minimum (migrasi 014).
-- absensi: snapshot koordinat check-in (lat/long perangkat),
-- jarak terhitung dari titik kantor (parameter kantor.*), dan
-- penanda DALAM_RADIUS/LUAR_RADIUS/TANPA_LOKASI. Check-in TIDAK
-- pernah ditolak karena lokasi — penanda hanya catatan.
ALTER TABLE karyawan ADD COLUMN jenis_kelamin VARCHAR(1) NULL;
ALTER TABLE karyawan ADD COLUMN provinsi VARCHAR(100) NULL;
ALTER TABLE karyawan ADD COLUMN kabupaten_kota VARCHAR(100) NULL;
ALTER TABLE absensi ADD COLUMN lokasi_lat DOUBLE NULL;
ALTER TABLE absensi ADD COLUMN lokasi_long DOUBLE NULL;
ALTER TABLE absensi ADD COLUMN jarak_meter DOUBLE NULL;
ALTER TABLE absensi ADD COLUMN penanda_lokasi VARCHAR(16) NULL;
