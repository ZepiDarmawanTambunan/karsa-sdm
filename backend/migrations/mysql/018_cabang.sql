-- Migrasi berversi 018 (dialek MySQL 8): CABANG (ringan, BUKAN
-- multi-tenant) — ronde perluasan 2026-12-09.
-- cabang adalah MASTER DATA lokasi kerja: karyawan.cabang_id
-- nullable menunjuk cabang tempatnya bekerja. TIDAK ada isolasi
-- data antar cabang dan TIDAK ada perubahan otorisasi: semua peran
-- tetap melihat semua cabang. Cabang tidak dihapus — dinonaktifkan.
CREATE TABLE IF NOT EXISTS cabang (
    id INT PRIMARY KEY AUTO_INCREMENT,
    nama VARCHAR(100) NOT NULL,
    kota VARCHAR(100) NOT NULL,
    alamat VARCHAR(255) NULL,
    aktif TINYINT(1) NOT NULL DEFAULT 1,
    dibuat_pada VARCHAR(32) NOT NULL,
    diubah_pada VARCHAR(32) NOT NULL
);
ALTER TABLE karyawan ADD COLUMN cabang_id INT NULL;
CREATE INDEX idx_karyawan_cabang ON karyawan (cabang_id);
