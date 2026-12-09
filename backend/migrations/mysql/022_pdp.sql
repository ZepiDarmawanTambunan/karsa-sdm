-- Migrasi berversi 022 (dialek MySQL 8): PERMINTAAN HAK SUBJEK
-- DATA (UU PDP No. 27/2022) — ronde perluasan 2026-12-09.
-- Tabel ini mencatat PROSES penanganan permintaan (AKSES /
-- PERBAIKAN / PENGHAPUSAN / KEBERATAN). Status SELESAI pada jenis
-- PENGHAPUSAN TIDAK menghapus data inti karyawan secara fisik:
-- tindak lanjutnya adalah penonaktifan/anonimisasi manual oleh
-- Admin HR di luar sistem (prinsip arsip: data tidak dihapus).
-- subjek_nama adalah snapshot teks (subjek bisa jadi bukan/tidak
-- lagi karyawan); karyawan_id nullable sebagai tautan longgar.
CREATE TABLE IF NOT EXISTS permintaan_pdp (
    id INT PRIMARY KEY AUTO_INCREMENT,
    karyawan_id INT NULL,
    subjek_nama VARCHAR(150) NOT NULL,
    jenis VARCHAR(16) NOT NULL,
    tanggal VARCHAR(10) NOT NULL,
    keterangan VARCHAR(500) NULL,
    status VARCHAR(16) NOT NULL DEFAULT 'MENUNGGU',
    ditangani_oleh VARCHAR(150) NULL,
    tanggal_selesai VARCHAR(10) NULL,
    dibuat_pada VARCHAR(32) NOT NULL,
    diubah_pada VARCHAR(32) NOT NULL
);
CREATE INDEX idx_pdp_status ON permintaan_pdp (status);
