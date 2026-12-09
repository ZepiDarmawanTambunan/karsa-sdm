-- Migrasi berversi 022 (dialek SQLite): PERMINTAAN HAK SUBJEK
-- DATA (UU PDP). Lihat berkas MySQL untuk penjelasan lengkap.
CREATE TABLE IF NOT EXISTS permintaan_pdp (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    karyawan_id INTEGER,
    subjek_nama TEXT NOT NULL,
    jenis TEXT NOT NULL,
    tanggal TEXT NOT NULL,
    keterangan TEXT,
    status TEXT NOT NULL DEFAULT 'MENUNGGU',
    ditangani_oleh TEXT,
    tanggal_selesai TEXT,
    dibuat_pada TEXT NOT NULL,
    diubah_pada TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_pdp_status ON permintaan_pdp (status);
