-- Migrasi berversi 015 (dialek SQLite): RIWAYAT KARIER & SURAT
-- PERINGATAN. Lihat berkas MySQL untuk penjelasan lengkap.
CREATE TABLE IF NOT EXISTS riwayat_karier (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    karyawan_id INTEGER NOT NULL,
    tanggal_efektif TEXT NOT NULL,
    jenis TEXT NOT NULL,
    dari_snapshot TEXT,
    ke_snapshot TEXT,
    keterangan TEXT,
    dibuat_pada TEXT NOT NULL,
    diubah_pada TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_karier_karyawan ON riwayat_karier (karyawan_id, tanggal_efektif);
CREATE TABLE IF NOT EXISTS surat_peringatan (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    karyawan_id INTEGER NOT NULL,
    tingkat TEXT NOT NULL,
    tanggal TEXT NOT NULL,
    alasan TEXT NOT NULL,
    berlaku_sampai TEXT NOT NULL,
    status TEXT NOT NULL DEFAULT 'AKTIF',
    dibuat_pada TEXT NOT NULL,
    diubah_pada TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_sp_karyawan ON surat_peringatan (karyawan_id);
CREATE INDEX IF NOT EXISTS idx_sp_berlaku ON surat_peringatan (berlaku_sampai);
