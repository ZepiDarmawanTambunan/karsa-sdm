-- Migrasi berversi 020 (dialek MySQL 8): PESANGON (PP 35/2021) —
-- ronde perluasan 2026-12-09.
-- ref_pesangon_band & ref_upmk_band: tabel masa kerja Pasal 40
-- ayat (2) & (3) sebagai DATA referensi (di-seed dari kode referensi,
-- dapat dilihat dari UI; min_bulan inklusif, max_bulan inklusif,
-- NULL = tanpa batas atas). alasan_phk: daftar alasan PHK beserta
-- pengali pesangon & UPMK-nya (Pasal 41-56, ringkas).
-- pesangon: catatan perhitungan PHK dengan SNAPSHOT penuh
-- (nama, alasan, pengali, masa kerja, upah, bulan & nominal tiap
-- komponen, penggantian hak manual, total) — riwayat tidak berubah
-- walau referensi/gaji berubah. Status: RENCANA / TERBAYAR.
CREATE TABLE IF NOT EXISTS ref_pesangon_band (
    id INT PRIMARY KEY AUTO_INCREMENT,
    min_bulan INT NOT NULL,
    max_bulan INT NULL,
    jumlah_bulan INT NOT NULL
);
CREATE TABLE IF NOT EXISTS ref_upmk_band (
    id INT PRIMARY KEY AUTO_INCREMENT,
    min_bulan INT NOT NULL,
    max_bulan INT NULL,
    jumlah_bulan INT NOT NULL
);
CREATE TABLE IF NOT EXISTS alasan_phk (
    id INT PRIMARY KEY AUTO_INCREMENT,
    kode VARCHAR(40) NOT NULL,
    nama VARCHAR(200) NOT NULL,
    pengali_pesangon DOUBLE NOT NULL,
    pengali_upmk DOUBLE NOT NULL,
    keterangan VARCHAR(255) NULL,
    aktif TINYINT(1) NOT NULL DEFAULT 1
);
CREATE TABLE IF NOT EXISTS pesangon (
    id INT PRIMARY KEY AUTO_INCREMENT,
    karyawan_id INT NOT NULL,
    karyawan_nama VARCHAR(150) NOT NULL,
    tanggal_phk VARCHAR(10) NOT NULL,
    alasan_kode VARCHAR(40) NOT NULL,
    alasan_nama VARCHAR(200) NOT NULL,
    pengali_pesangon DOUBLE NOT NULL,
    pengali_upmk DOUBLE NOT NULL,
    masa_kerja_bulan INT NOT NULL,
    upah_sebulan BIGINT NOT NULL,
    bulan_pesangon INT NOT NULL,
    nominal_pesangon BIGINT NOT NULL,
    bulan_upmk INT NOT NULL,
    nominal_upmk BIGINT NOT NULL,
    penggantian_hak BIGINT NOT NULL DEFAULT 0,
    total BIGINT NOT NULL,
    status VARCHAR(16) NOT NULL DEFAULT 'RENCANA',
    keterangan VARCHAR(255) NULL,
    dibuat_pada VARCHAR(32) NOT NULL,
    diubah_pada VARCHAR(32) NOT NULL
);
CREATE INDEX idx_pesangon_karyawan ON pesangon (karyawan_id);
