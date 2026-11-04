-- Migrasi berversi 006 (dialek MySQL 8): PERJALANAN DINAS —
-- pengajuan perjalanan dinas karyawan dengan rincian biaya.
-- total_biaya DIHITUNG SERVER saat pengajuan dibuat:
--   biaya_transport + biaya_penginapan + uang_harian x jumlah hari
--   inklusif (tanggal_berangkat s/d tanggal_kembali).
-- Riwayat menyimpan SNAPSHOT teks nama/divisi/jabatan karyawan saat
-- pengajuan dibuat (prinsip yang sama dengan migrasi 002): perubahan
-- master karyawan sesudahnya tidak mengubah riwayat perjalanan.
-- Pengajuan TIDAK dihapus: statusnya Menunggu/Disetujui/Ditolak.
-- Persetujuan membuat baris absensi berstatus "Dinas" (lihat service
-- perjalanan); lampiran dokumen memakai tabel dokumen (migrasi 005)
-- dengan pemilik_tipe = 'DINAS'.
CREATE TABLE IF NOT EXISTS perjalanan_dinas (
    id INT NOT NULL AUTO_INCREMENT PRIMARY KEY,
    karyawan_id INT NOT NULL,
    tujuan VARCHAR(150) NOT NULL,
    keperluan VARCHAR(500) NOT NULL,
    tanggal_berangkat VARCHAR(10) NOT NULL,
    tanggal_kembali VARCHAR(10) NOT NULL,
    biaya_transport BIGINT NOT NULL DEFAULT 0,
    biaya_penginapan BIGINT NOT NULL DEFAULT 0,
    uang_harian BIGINT NOT NULL DEFAULT 0,
    total_biaya BIGINT NOT NULL DEFAULT 0,
    status VARCHAR(20) NOT NULL DEFAULT 'Menunggu',
    nama_snapshot VARCHAR(100) NULL,
    divisi_snapshot VARCHAR(100) NULL,
    jabatan_snapshot VARCHAR(100) NULL,
    dibuat_pada VARCHAR(30) NOT NULL,
    KEY idx_perjalanan_karyawan (karyawan_id),
    KEY idx_perjalanan_status (status)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;
