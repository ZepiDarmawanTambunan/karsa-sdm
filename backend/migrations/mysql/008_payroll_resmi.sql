-- Migrasi berversi 008 (dialek MySQL 8): PAYROLL RESMI (Rancangan
-- Bab 4 & 11). Karyawan mendapat kolom perpajakan/BPJS; komponen gaji
-- menjadi DATA (definisi + penugasan per karyawan dengan override);
-- payroll menyimpan hasil resmi + snapshot konteks perhitungan;
-- payroll_detail menyimpan rincian per baris (snapshot teks & angka)
-- agar riwayat tidak berubah saat master/parameter berubah.
ALTER TABLE karyawan ADD COLUMN status_ptkp VARCHAR(8) NOT NULL DEFAULT 'TK/0';
ALTER TABLE karyawan ADD COLUMN npwp VARCHAR(32) NULL;
ALTER TABLE karyawan ADD COLUMN kelas_risiko_jkk INT NULL;
ALTER TABLE karyawan ADD COLUMN ikut_bpjs_kes TINYINT(1) NOT NULL DEFAULT 1;
ALTER TABLE karyawan ADD COLUMN ikut_bpjs_tk TINYINT(1) NOT NULL DEFAULT 1;
ALTER TABLE karyawan ADD COLUMN nama_bank VARCHAR(100) NULL;
ALTER TABLE karyawan ADD COLUMN rekening_bank VARCHAR(32) NULL;
CREATE TABLE IF NOT EXISTS komponen_gaji (
    id INT NOT NULL AUTO_INCREMENT PRIMARY KEY,
    nama VARCHAR(150) NOT NULL,
    jenis VARCHAR(16) NOT NULL,
    basis VARCHAR(16) NOT NULL,
    nilai_persen DOUBLE NULL,
    nilai_nominal BIGINT NULL,
    kena_pajak TINYINT(1) NOT NULL DEFAULT 1,
    masuk_dasar_bpjs TINYINT(1) NOT NULL DEFAULT 0,
    tetap TINYINT(1) NOT NULL DEFAULT 0,
    aktif TINYINT(1) NOT NULL DEFAULT 1,
    dibuat_pada VARCHAR(30) NOT NULL
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;
CREATE TABLE IF NOT EXISTS karyawan_komponen (
    id INT NOT NULL AUTO_INCREMENT PRIMARY KEY,
    karyawan_id INT NOT NULL,
    komponen_id INT NOT NULL,
    nilai_persen_override DOUBLE NULL,
    nilai_nominal_override BIGINT NULL,
    aktif TINYINT(1) NOT NULL DEFAULT 1,
    UNIQUE KEY uq_karyawan_komponen (karyawan_id, komponen_id)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;
ALTER TABLE payroll ADD COLUMN bruto_pajak BIGINT NOT NULL DEFAULT 0;
ALTER TABLE payroll ADD COLUMN total_beban_perusahaan BIGINT NOT NULL DEFAULT 0;
ALTER TABLE payroll ADD COLUMN status_ptkp_snapshot VARCHAR(8) NULL;
ALTER TABLE payroll ADD COLUMN kategori_ter_snapshot VARCHAR(1) NULL;
ALTER TABLE payroll ADD COLUMN tarif_ter_snapshot DOUBLE NULL;
ALTER TABLE payroll ADD COLUMN bulan_terakhir TINYINT(1) NOT NULL DEFAULT 0;
ALTER TABLE payroll ADD COLUMN versi_parameter_snapshot TEXT NULL;
CREATE TABLE IF NOT EXISTS payroll_detail (
    id INT NOT NULL AUTO_INCREMENT PRIMARY KEY,
    payroll_id INT NOT NULL,
    nama_snapshot VARCHAR(200) NOT NULL,
    jenis VARCHAR(16) NOT NULL,
    jumlah BIGINT NOT NULL,
    urutan INT NOT NULL DEFAULT 0,
    keterangan VARCHAR(255) NULL,
    KEY idx_payroll_detail (payroll_id, urutan)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;
-- Baris payroll LAMA (rumus contoh) diberi satu baris penanda agar
-- halaman slip tetap dapat dirender jujur sebagai perhitungan lama.
-- Baris lama TIDAK dihitung ulang.
INSERT INTO payroll_detail (payroll_id, nama_snapshot, jenis, jumlah, urutan, keterangan)
SELECT id, 'Gaji bersih (perhitungan contoh lama)', 'INFO', gaji_bersih, 99,
       'Dihitung dengan rumus contoh sebelum payroll resmi (migrasi 008)'
FROM payroll;
