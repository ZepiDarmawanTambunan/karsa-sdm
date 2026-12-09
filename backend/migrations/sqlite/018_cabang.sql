-- Migrasi berversi 018 (dialek SQLite): CABANG (ringan, BUKAN
-- multi-tenant). Lihat berkas MySQL untuk penjelasan lengkap.
CREATE TABLE IF NOT EXISTS cabang (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    nama TEXT NOT NULL,
    kota TEXT NOT NULL,
    alamat TEXT,
    aktif INTEGER NOT NULL DEFAULT 1,
    dibuat_pada TEXT NOT NULL,
    diubah_pada TEXT NOT NULL
);
ALTER TABLE karyawan ADD COLUMN cabang_id INTEGER;
CREATE INDEX IF NOT EXISTS idx_karyawan_cabang ON karyawan (cabang_id);
