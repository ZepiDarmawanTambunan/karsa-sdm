-- Migrasi berversi 014 (dialek MySQL 8): UPAH MINIMUM (UMP/UMK)
-- sebagai MASTER DATA. Satu baris = satu wilayah-tahun: provinsi
-- wajib; kabupaten_kota NULL berarti UMP tingkat provinsi, terisi
-- berarti UMK kabupaten/kota itu. Resolusi untuk seorang karyawan:
-- baris kabupaten/kota yang cocok didahulukan, fallback baris
-- provinsi (kabupaten_kota NULL), untuk tahun berjalan.
-- Baris dinonaktifkan (aktif=0), tidak dihapus.
CREATE TABLE IF NOT EXISTS upah_minimum (
    id INT NOT NULL AUTO_INCREMENT PRIMARY KEY,
    provinsi VARCHAR(100) NOT NULL,
    kabupaten_kota VARCHAR(100) NULL,
    tahun INT NOT NULL,
    nilai BIGINT NOT NULL,
    aktif TINYINT(1) NOT NULL DEFAULT 1,
    dibuat_pada VARCHAR(30) NOT NULL,
    diubah_pada VARCHAR(30) NOT NULL,
    KEY idx_upah_minimum_wilayah (provinsi, tahun)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;
