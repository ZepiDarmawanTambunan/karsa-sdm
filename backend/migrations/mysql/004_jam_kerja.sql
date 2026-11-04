-- Migrasi berversi 004 (dialek MySQL 8): JAM KERJA — pola FIXED
-- (tetap) dan pola SHIFT, roster per karyawan per tanggal, serta
-- kolom SNAPSHOT jadwal pada catatan absensi.
-- Prinsip snapshot yang sama seperti migrasi 002: baris absensi
-- menyimpan nama pola + jam masuk/keluar jadwal yang berlaku SAAT
-- check-in, supaya perubahan pola/shift sesudahnya tidak mengubah
-- riwayat absensi lama. Baris lama di-backfill dengan pola tetap
-- bawaan 08:00-17:00 (perilaku aturan lama memang hardcode 08:00).
CREATE TABLE IF NOT EXISTS jam_kerja (
    id INT NOT NULL AUTO_INCREMENT PRIMARY KEY,
    nama VARCHAR(100) NOT NULL UNIQUE,
    tipe VARCHAR(10) NOT NULL,
    jam_masuk VARCHAR(5) NOT NULL,
    jam_keluar VARCHAR(5) NOT NULL,
    lintas_hari TINYINT(1) NOT NULL DEFAULT 0,
    toleransi_menit INT NOT NULL DEFAULT 0,
    hari_kerja VARCHAR(50) NULL,
    aktif TINYINT(1) NOT NULL DEFAULT 1
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;
CREATE TABLE IF NOT EXISTS roster (
    id INT NOT NULL AUTO_INCREMENT PRIMARY KEY,
    karyawan_id INT NOT NULL,
    tanggal VARCHAR(10) NOT NULL,
    jam_kerja_id INT NOT NULL,
    UNIQUE KEY uq_roster_karyawan_tanggal (karyawan_id, tanggal)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;
ALTER TABLE absensi ADD COLUMN jadwal_nama_snapshot VARCHAR(100) NULL;
ALTER TABLE absensi ADD COLUMN jadwal_masuk_snapshot VARCHAR(5) NULL;
ALTER TABLE absensi ADD COLUMN jadwal_keluar_snapshot VARCHAR(5) NULL;
ALTER TABLE absensi ADD COLUMN keterangan VARCHAR(255) NULL;
UPDATE absensi SET jadwal_nama_snapshot = 'Tetap (Senin-Jumat)', jadwal_masuk_snapshot = '08:00', jadwal_keluar_snapshot = '17:00' WHERE jadwal_nama_snapshot IS NULL;
