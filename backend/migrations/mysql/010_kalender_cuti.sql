-- Migrasi berversi 010 (dialek MySQL 8): KALENDER LIBUR + MASTER
-- JENIS CUTI + SALDO CUTI (Rancangan Bab 6 & 11).
-- hari_libur: data awal 2026 diisi seed aplikasi dari SKB 3 Menteri
-- (dapat diubah Admin HR) — dipakai penentuan hari libur lembur.
-- jenis_cuti: master sebagai DATA (bukan enum hardcode), diisi seed
-- aplikasi. Pengajuan cuti menyimpan jenis_cuti_id + kolom jenis
-- TEKS snapshot seperti sebelumnya (riwayat tidak berubah).
-- saldo_cuti: kuota per karyawan per jenis per tahun; sisa dihitung
-- (kuota_awal + dibawa - terpakai), tidak disimpan.
CREATE TABLE IF NOT EXISTS hari_libur (
    id INT NOT NULL AUTO_INCREMENT PRIMARY KEY,
    tanggal VARCHAR(10) NOT NULL,
    nama VARCHAR(200) NOT NULL,
    jenis VARCHAR(16) NOT NULL DEFAULT 'NASIONAL',
    sumber VARCHAR(255) NULL,
    aktif TINYINT(1) NOT NULL DEFAULT 1,
    KEY idx_hari_libur_tanggal (tanggal)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;
CREATE TABLE IF NOT EXISTS jenis_cuti (
    id INT NOT NULL AUTO_INCREMENT PRIMARY KEY,
    kode VARCHAR(32) NOT NULL UNIQUE,
    nama VARCHAR(100) NOT NULL,
    kuota_hari DOUBLE NULL,
    satuan_kuota VARCHAR(16) NOT NULL DEFAULT 'HARI',
    berbayar TINYINT(1) NOT NULL DEFAULT 1,
    butuh_lampiran TINYINT(1) NOT NULL DEFAULT 0,
    kategori_lampiran VARCHAR(100) NULL,
    khusus_gender VARCHAR(1) NULL,
    pengurang_kuota_tahunan TINYINT(1) NOT NULL DEFAULT 0,
    aktif TINYINT(1) NOT NULL DEFAULT 1,
    urutan INT NOT NULL DEFAULT 0
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;
CREATE TABLE IF NOT EXISTS saldo_cuti (
    id INT NOT NULL AUTO_INCREMENT PRIMARY KEY,
    karyawan_id INT NOT NULL,
    jenis_cuti_id INT NOT NULL,
    tahun INT NOT NULL,
    kuota_awal DOUBLE NOT NULL DEFAULT 0,
    dibawa DOUBLE NOT NULL DEFAULT 0,
    terpakai DOUBLE NOT NULL DEFAULT 0,
    UNIQUE KEY uq_saldo_cuti (karyawan_id, jenis_cuti_id, tahun)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;
ALTER TABLE cuti ADD COLUMN jenis_cuti_id INT NULL;
ALTER TABLE cuti ADD COLUMN jumlah_hari DOUBLE NULL;
ALTER TABLE cuti ADD COLUMN saldo_dikonsumsi TINYINT(1) NOT NULL DEFAULT 0;
