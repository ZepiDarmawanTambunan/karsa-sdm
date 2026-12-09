-- Migrasi berversi 021 (dialek MySQL 8): PELATIHAN & SERTIFIKASI —
-- ronde perluasan 2026-12-09.
-- Status sertifikat TIDAK disimpan: dihitung dari berlaku_sampai
-- (KEDALUWARSA bila lewat; MENDEKATI_KEDALUWARSA bila <= 60 hari;
-- selain itu AKTIF; tanpa berlaku_sampai = AKTIF).
-- Sertifikat fisik memakai sistem dokumen (pemilik PELATIHAN,
-- kategori "Sertifikat").
CREATE TABLE IF NOT EXISTS pelatihan (
    id INT PRIMARY KEY AUTO_INCREMENT,
    karyawan_id INT NOT NULL,
    nama_pelatihan VARCHAR(200) NOT NULL,
    penyelenggara VARCHAR(150) NOT NULL,
    tanggal_mulai VARCHAR(10) NOT NULL,
    tanggal_selesai VARCHAR(10) NOT NULL,
    nomor_sertifikat VARCHAR(100) NULL,
    berlaku_sampai VARCHAR(10) NULL,
    keterangan VARCHAR(255) NULL,
    dibuat_pada VARCHAR(32) NOT NULL,
    diubah_pada VARCHAR(32) NOT NULL
);
CREATE INDEX idx_pelatihan_karyawan ON pelatihan (karyawan_id);
CREATE INDEX idx_pelatihan_berlaku ON pelatihan (berlaku_sampai);
