-- Migrasi berversi 023 (dialek SQLite): FOTO ABSENSI ONLINE.
-- Lihat berkas MySQL untuk penjelasan lengkap.
ALTER TABLE absensi ADD COLUMN foto_masuk TEXT;
ALTER TABLE absensi ADD COLUMN foto_keluar TEXT;
