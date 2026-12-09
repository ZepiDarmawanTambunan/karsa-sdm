-- Migrasi berversi 021 (dialek SQLite): PELATIHAN & SERTIFIKASI.
-- Lihat berkas MySQL untuk penjelasan lengkap.
CREATE TABLE IF NOT EXISTS pelatihan (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    karyawan_id INTEGER NOT NULL,
    nama_pelatihan TEXT NOT NULL,
    penyelenggara TEXT NOT NULL,
    tanggal_mulai TEXT NOT NULL,
    tanggal_selesai TEXT NOT NULL,
    nomor_sertifikat TEXT,
    berlaku_sampai TEXT,
    keterangan TEXT,
    dibuat_pada TEXT NOT NULL,
    diubah_pada TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_pelatihan_karyawan ON pelatihan (karyawan_id);
CREATE INDEX IF NOT EXISTS idx_pelatihan_berlaku ON pelatihan (berlaku_sampai);
