-- Migrasi berversi 003 (dialek MySQL 8): status AKTIF untuk akun login
-- (tabel users). Akun yang berelasi (riwayat login, tautan karyawan)
-- TIDAK dihapus — dinonaktifkan, mengikuti prinsip yang sama seperti
-- karyawan. Default 1 (aktif) agar semua akun lama langsung aktif.
ALTER TABLE users ADD COLUMN aktif TINYINT(1) NOT NULL DEFAULT 1;
