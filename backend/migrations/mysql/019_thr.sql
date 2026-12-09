-- Migrasi berversi 019 (dialek MySQL 8): THR (Tunjangan Hari Raya)
-- — ronde perluasan 2026-12-09.
-- jadwal_thr: satu jadwal pembayaran per tahun (tanggal bayar
-- diatur Admin HR). thr_penerima: daftar penerima dengan SNAPSHOT
-- (nama, divisi, masa kerja bulan, upah sebulan, nominal) yang
-- dibekukan saat jadwal dibuat / dihitung ulang — perubahan gaji
-- sesudahnya tidak mengubah jadwal yang sudah dibuat.
-- Status jadwal: RENCANA / TERBAYAR. THR TERBAYAR masuk payroll
-- bulan tanggal_bayar sebagai penghasilan kena pajak (baris
-- rincian "THR <tahun>"); payroll_id mencatat slip tempatnya masuk
-- (idempoten mengikuti keunikan baris payroll per periode).
CREATE TABLE IF NOT EXISTS jadwal_thr (
    id INT PRIMARY KEY AUTO_INCREMENT,
    tahun INT NOT NULL,
    tanggal_bayar VARCHAR(10) NOT NULL,
    keterangan VARCHAR(255) NULL,
    status VARCHAR(16) NOT NULL DEFAULT 'RENCANA',
    dibuat_pada VARCHAR(32) NOT NULL,
    diubah_pada VARCHAR(32) NOT NULL,
    dibayar_pada VARCHAR(32) NULL
);
CREATE TABLE IF NOT EXISTS thr_penerima (
    id INT PRIMARY KEY AUTO_INCREMENT,
    jadwal_id INT NOT NULL,
    karyawan_id INT NOT NULL,
    karyawan_nama VARCHAR(150) NOT NULL,
    divisi VARCHAR(100) NOT NULL,
    masa_kerja_bulan INT NOT NULL,
    upah_sebulan BIGINT NOT NULL,
    nominal BIGINT NOT NULL,
    payroll_id INT NULL
);
CREATE INDEX idx_thr_penerima_jadwal ON thr_penerima (jadwal_id);
CREATE INDEX idx_thr_penerima_karyawan ON thr_penerima (karyawan_id);
