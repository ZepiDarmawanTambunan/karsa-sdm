-- Migrasi berversi 014 (dialek SQLite): UPAH MINIMUM (UMP/UMK)
-- sebagai MASTER DATA. Lihat berkas MySQL untuk penjelasan lengkap.
CREATE TABLE IF NOT EXISTS upah_minimum (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    provinsi TEXT NOT NULL,
    kabupaten_kota TEXT,
    tahun INTEGER NOT NULL,
    nilai INTEGER NOT NULL,
    aktif INTEGER NOT NULL DEFAULT 1,
    dibuat_pada TEXT NOT NULL,
    diubah_pada TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_upah_minimum_wilayah ON upah_minimum (provinsi, tahun);
