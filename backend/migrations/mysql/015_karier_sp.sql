-- Migrasi berversi 015 (dialek MySQL 8): RIWAYAT KARIER & SURAT
-- PERINGATAN. riwayat_karier menyimpan SNAPSHOT TEKS nilai
-- dari/ke (jabatan/gaji/divisi sebagai teks) — BUKAN relasi hidup —
-- agar riwayat tidak berubah saat data master berubah.
-- surat_peringatan: tingkat SP1/SP2/SP3 dengan masa berlaku;
-- status tersimpan AKTIF/DICABUT/DIARSIPKAN (tidak dihapus);
-- status tampil "berlaku" dihitung dari tanggal (AKTIF dan
-- hari ini <= berlaku_sampai).
CREATE TABLE IF NOT EXISTS riwayat_karier (
    id INT NOT NULL AUTO_INCREMENT PRIMARY KEY,
    karyawan_id INT NOT NULL,
    tanggal_efektif VARCHAR(10) NOT NULL,
    jenis VARCHAR(24) NOT NULL,
    dari_snapshot VARCHAR(255) NULL,
    ke_snapshot VARCHAR(255) NULL,
    keterangan TEXT NULL,
    dibuat_pada VARCHAR(30) NOT NULL,
    diubah_pada VARCHAR(30) NOT NULL,
    KEY idx_karier_karyawan (karyawan_id, tanggal_efektif)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;
CREATE TABLE IF NOT EXISTS surat_peringatan (
    id INT NOT NULL AUTO_INCREMENT PRIMARY KEY,
    karyawan_id INT NOT NULL,
    tingkat VARCHAR(4) NOT NULL,
    tanggal VARCHAR(10) NOT NULL,
    alasan TEXT NOT NULL,
    berlaku_sampai VARCHAR(10) NOT NULL,
    status VARCHAR(16) NOT NULL DEFAULT 'AKTIF',
    dibuat_pada VARCHAR(30) NOT NULL,
    diubah_pada VARCHAR(30) NOT NULL,
    KEY idx_sp_karyawan (karyawan_id),
    KEY idx_sp_berlaku (berlaku_sampai)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;
