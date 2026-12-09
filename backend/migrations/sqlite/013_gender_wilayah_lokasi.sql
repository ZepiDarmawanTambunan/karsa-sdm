-- Migrasi berversi 013 (dialek SQLite): JENIS KELAMIN & WILAYAH
-- karyawan + LOKASI CHECK-IN absensi (ronde pelengkapan 2026-12-09).
-- Lihat berkas MySQL untuk penjelasan lengkap.
ALTER TABLE karyawan ADD COLUMN jenis_kelamin TEXT;
ALTER TABLE karyawan ADD COLUMN provinsi TEXT;
ALTER TABLE karyawan ADD COLUMN kabupaten_kota TEXT;
ALTER TABLE absensi ADD COLUMN lokasi_lat REAL;
ALTER TABLE absensi ADD COLUMN lokasi_long REAL;
ALTER TABLE absensi ADD COLUMN jarak_meter REAL;
ALTER TABLE absensi ADD COLUMN penanda_lokasi TEXT;
