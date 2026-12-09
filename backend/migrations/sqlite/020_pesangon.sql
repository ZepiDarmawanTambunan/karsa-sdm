-- Migrasi berversi 020 (dialek SQLite): PESANGON (referensi PP
-- 35/2021 + catatan perhitungan snapshot). Lihat berkas MySQL
-- untuk penjelasan lengkap.
CREATE TABLE IF NOT EXISTS ref_pesangon_band (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    min_bulan INTEGER NOT NULL,
    max_bulan INTEGER,
    jumlah_bulan INTEGER NOT NULL
);
CREATE TABLE IF NOT EXISTS ref_upmk_band (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    min_bulan INTEGER NOT NULL,
    max_bulan INTEGER,
    jumlah_bulan INTEGER NOT NULL
);
CREATE TABLE IF NOT EXISTS alasan_phk (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    kode TEXT NOT NULL,
    nama TEXT NOT NULL,
    pengali_pesangon REAL NOT NULL,
    pengali_upmk REAL NOT NULL,
    keterangan TEXT,
    aktif INTEGER NOT NULL DEFAULT 1
);
CREATE TABLE IF NOT EXISTS pesangon (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    karyawan_id INTEGER NOT NULL,
    karyawan_nama TEXT NOT NULL,
    tanggal_phk TEXT NOT NULL,
    alasan_kode TEXT NOT NULL,
    alasan_nama TEXT NOT NULL,
    pengali_pesangon REAL NOT NULL,
    pengali_upmk REAL NOT NULL,
    masa_kerja_bulan INTEGER NOT NULL,
    upah_sebulan INTEGER NOT NULL,
    bulan_pesangon INTEGER NOT NULL,
    nominal_pesangon INTEGER NOT NULL,
    bulan_upmk INTEGER NOT NULL,
    nominal_upmk INTEGER NOT NULL,
    penggantian_hak INTEGER NOT NULL DEFAULT 0,
    total INTEGER NOT NULL,
    status TEXT NOT NULL DEFAULT 'RENCANA',
    keterangan TEXT,
    dibuat_pada TEXT NOT NULL,
    diubah_pada TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_pesangon_karyawan ON pesangon (karyawan_id);
