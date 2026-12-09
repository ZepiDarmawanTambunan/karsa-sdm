-- Migrasi berversi 016 (dialek MySQL 8): KLAIM (reimbursement)
-- & KASBON (pinjaman karyawan).
-- kategori_klaim: master ringan yang dapat ditambah Admin HR;
-- klaim menyimpan kategori_id + kategori_snapshot TEKS.
-- klaim mengikuti alur persetujuan berjenjang generik yang sama
-- (MENUNGGU_ATASAN -> MENUNGGU_HR -> Disetujui). Klaim Disetujui
-- yang belum masuk payroll menjadi penghasilan NON-kena-pajak
-- pada generate payroll periode bulan tanggal klaim (penanda
-- masuk_payroll + payroll_id, idempotent seperti lembur).
-- kasbon: sisa TIDAK disimpan — dihitung dari nominal dikurangi
-- jumlah kasbon_pembayaran. Pembayaran hanya lahir dari generate
-- payroll (satu baris per kasbon per payroll -> regenerate tidak
-- menggandakan potongan). Status AKTIF/LUNAS/DIBATALKAN; kasbon
-- tidak dihapus.
CREATE TABLE IF NOT EXISTS kategori_klaim (
    id INT NOT NULL AUTO_INCREMENT PRIMARY KEY,
    nama VARCHAR(100) NOT NULL,
    aktif TINYINT(1) NOT NULL DEFAULT 1,
    dibuat_pada VARCHAR(30) NOT NULL
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;
CREATE TABLE IF NOT EXISTS klaim (
    id INT NOT NULL AUTO_INCREMENT PRIMARY KEY,
    karyawan_id INT NOT NULL,
    kategori_id INT NULL,
    kategori_snapshot VARCHAR(100) NOT NULL,
    tanggal VARCHAR(10) NOT NULL,
    nominal BIGINT NOT NULL,
    keterangan TEXT NULL,
    status VARCHAR(20) NOT NULL,
    masuk_payroll TINYINT(1) NOT NULL DEFAULT 0,
    payroll_id INT NULL,
    nama_snapshot VARCHAR(150) NULL,
    divisi_snapshot VARCHAR(100) NULL,
    dibuat_pada VARCHAR(30) NOT NULL,
    diubah_pada VARCHAR(30) NOT NULL,
    KEY idx_klaim_karyawan (karyawan_id),
    KEY idx_klaim_payroll (status, masuk_payroll, tanggal)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;
CREATE TABLE IF NOT EXISTS kasbon (
    id INT NOT NULL AUTO_INCREMENT PRIMARY KEY,
    karyawan_id INT NOT NULL,
    tanggal VARCHAR(10) NOT NULL,
    nominal BIGINT NOT NULL,
    cicilan_per_bulan BIGINT NOT NULL,
    status VARCHAR(16) NOT NULL DEFAULT 'AKTIF',
    keterangan TEXT NULL,
    nama_snapshot VARCHAR(150) NULL,
    divisi_snapshot VARCHAR(100) NULL,
    dibuat_pada VARCHAR(30) NOT NULL,
    diubah_pada VARCHAR(30) NOT NULL,
    KEY idx_kasbon_karyawan (karyawan_id, status)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;
CREATE TABLE IF NOT EXISTS kasbon_pembayaran (
    id INT NOT NULL AUTO_INCREMENT PRIMARY KEY,
    kasbon_id INT NOT NULL,
    payroll_id INT NOT NULL,
    nominal BIGINT NOT NULL,
    dibuat_pada VARCHAR(30) NOT NULL,
    UNIQUE KEY uq_kasbon_payroll (kasbon_id, payroll_id),
    KEY idx_kasbon_pembayaran_kasbon (kasbon_id)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;
