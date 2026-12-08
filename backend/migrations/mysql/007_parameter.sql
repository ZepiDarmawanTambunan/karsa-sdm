-- Migrasi berversi 007 (dialek MySQL 8): PENGATURAN PARAMETER berversi
-- + tabel referensi pajak sebagai DATA (Rancangan Bab 3 & 11).
-- parameter_sistem: setiap perubahan membuat BARIS VERSI BARU (baris
-- lama tidak ditimpa) agar perhitungan periode lama dapat diaudit dan
-- slip lama tidak berubah. Nilai efektif pada suatu tanggal = baris
-- aktif dengan berlaku_mulai terbaru yang <= tanggal itu.
-- Tabel ref_* diisi oleh seed aplikasi (services/seed_referensi.rs)
-- dari Lampiran PP 58/2023 jo. PMK 168/2023 — BUKAN hardcode di rumus.
CREATE TABLE IF NOT EXISTS parameter_sistem (
    id INT NOT NULL AUTO_INCREMENT PRIMARY KEY,
    kunci VARCHAR(64) NOT NULL,
    nilai VARCHAR(64) NOT NULL,
    satuan VARCHAR(32) NOT NULL DEFAULT '',
    kelompok VARCHAR(32) NOT NULL DEFAULT '',
    label VARCHAR(150) NOT NULL DEFAULT '',
    jenis VARCHAR(16) NOT NULL DEFAULT 'KEBIJAKAN',
    nilai_regulasi VARCHAR(64) NULL,
    sumber_regulasi VARCHAR(255) NULL,
    min_sah DOUBLE NULL,
    maks_sah DOUBLE NULL,
    berlaku_mulai VARCHAR(10) NOT NULL,
    alasan VARCHAR(255) NULL,
    aktif TINYINT(1) NOT NULL DEFAULT 1,
    diubah_oleh_id INT NULL,
    diubah_oleh_nama VARCHAR(150) NULL,
    dibuat_pada VARCHAR(30) NOT NULL,
    KEY idx_parameter_kunci (kunci, berlaku_mulai)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;
CREATE TABLE IF NOT EXISTS ref_ptkp (
    status_ptkp VARCHAR(8) NOT NULL PRIMARY KEY,
    nilai_tahunan BIGINT NOT NULL,
    kategori_ter VARCHAR(1) NOT NULL
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;
CREATE TABLE IF NOT EXISTS ref_tarif_pasal17 (
    id INT NOT NULL AUTO_INCREMENT PRIMARY KEY,
    batas_bawah BIGINT NOT NULL,
    batas_atas BIGINT NULL,
    tarif_persen DOUBLE NOT NULL
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;
CREATE TABLE IF NOT EXISTS ref_tarif_ter (
    id INT NOT NULL AUTO_INCREMENT PRIMARY KEY,
    kategori VARCHAR(1) NOT NULL,
    batas_bawah BIGINT NOT NULL,
    batas_atas BIGINT NULL,
    tarif_persen DOUBLE NOT NULL,
    KEY idx_ref_ter_kategori (kategori, batas_bawah)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;
