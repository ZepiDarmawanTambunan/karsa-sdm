-- Migrasi berversi 009 (dialek MySQL 8): LEMBUR (Rancangan Bab 5
-- & 11). Jam & upah disimpan sebagai SNAPSHOT hasil hitung saat
-- pengajuan dibuat/direalisasikan — perubahan parameter sesudahnya
-- tidak mengubah pengajuan lama. Status mengikuti alur persetujuan
-- berjenjang (migrasi 012): MENUNGGU_ATASAN / MENUNGGU_HR /
-- Disetujui / Ditolak / Dibatalkan. Lembur yang Disetujui otomatis
-- menjadi komponen OTOMATIS "Upah Lembur" pada generate payroll
-- periode tanggalnya (flag masuk_payroll + payroll_id penanda).
CREATE TABLE IF NOT EXISTS lembur (
    id INT NOT NULL AUTO_INCREMENT PRIMARY KEY,
    karyawan_id INT NOT NULL,
    tanggal VARCHAR(10) NOT NULL,
    jam_mulai VARCHAR(5) NOT NULL,
    jam_selesai VARCHAR(5) NOT NULL,
    jenis VARCHAR(16) NOT NULL,
    alasan VARCHAR(255) NOT NULL DEFAULT '',
    status VARCHAR(32) NOT NULL DEFAULT 'MENUNGGU_HR',
    total_jam DOUBLE NOT NULL DEFAULT 0,
    upah_sejam_snapshot BIGINT NOT NULL DEFAULT 0,
    dasar_upah_snapshot BIGINT NOT NULL DEFAULT 0,
    total_upah BIGINT NOT NULL DEFAULT 0,
    pola_snapshot VARCHAR(16) NULL,
    masuk_payroll TINYINT(1) NOT NULL DEFAULT 0,
    payroll_id INT NULL,
    nama_snapshot VARCHAR(150) NULL,
    divisi_snapshot VARCHAR(100) NULL,
    dibuat_pada VARCHAR(30) NOT NULL,
    diubah_pada VARCHAR(30) NOT NULL,
    KEY idx_lembur_karyawan (karyawan_id, tanggal)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;
CREATE TABLE IF NOT EXISTS lembur_segm (
    id INT NOT NULL AUTO_INCREMENT PRIMARY KEY,
    lembur_id INT NOT NULL,
    pengali DOUBLE NOT NULL,
    jam DOUBLE NOT NULL,
    jumlah BIGINT NOT NULL,
    urutan INT NOT NULL DEFAULT 0,
    KEY idx_lembur_segm (lembur_id, urutan)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;
