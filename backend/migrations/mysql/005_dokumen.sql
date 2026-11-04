-- Migrasi berversi 005 (dialek MySQL 8): DOKUMEN — metadata berkas
-- yang diunggah untuk karyawan / kandidat / cuti. Berkas fisik
-- disimpan di folder uploads dengan nama acak (UUID + ekstensi dari
-- magic bytes); tabel ini hanya menyimpan metadata + nama_simpan.
-- Dokumen TIDAK dihapus: dinonaktifkan (arsip, kolom aktif) dan
-- dapat dipulihkan; berkas fisik tetap disimpan.
CREATE TABLE IF NOT EXISTS dokumen (
    id INT NOT NULL AUTO_INCREMENT PRIMARY KEY,
    pemilik_tipe VARCHAR(20) NOT NULL,
    pemilik_id INT NOT NULL,
    kategori VARCHAR(100) NOT NULL,
    nama_asli VARCHAR(255) NOT NULL,
    nama_simpan VARCHAR(100) NOT NULL,
    mime VARCHAR(150) NOT NULL,
    ukuran BIGINT NOT NULL,
    diupload_oleh_id INT NOT NULL,
    pengunggah_snapshot VARCHAR(100) NOT NULL,
    aktif TINYINT(1) NOT NULL DEFAULT 1,
    dibuat_pada VARCHAR(30) NOT NULL,
    KEY idx_dokumen_pemilik (pemilik_tipe, pemilik_id)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;
