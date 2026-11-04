-- Migrasi berversi 003 (dialek SQLite): status AKTIF untuk akun login
-- (tabel users). Akun yang berelasi TIDAK dihapus — dinonaktifkan,
-- mengikuti prinsip yang sama seperti karyawan. Default 1 (aktif)
-- agar semua akun lama langsung aktif.
ALTER TABLE users ADD COLUMN aktif INTEGER NOT NULL DEFAULT 1;
