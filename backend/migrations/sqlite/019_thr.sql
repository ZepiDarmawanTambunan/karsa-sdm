-- Migrasi berversi 019 (dialek SQLite): THR (jadwal + penerima
-- snapshot). Lihat berkas MySQL untuk penjelasan lengkap.
CREATE TABLE IF NOT EXISTS jadwal_thr (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    tahun INTEGER NOT NULL,
    tanggal_bayar TEXT NOT NULL,
    keterangan TEXT,
    status TEXT NOT NULL DEFAULT 'RENCANA',
    dibuat_pada TEXT NOT NULL,
    diubah_pada TEXT NOT NULL,
    dibayar_pada TEXT
);
CREATE TABLE IF NOT EXISTS thr_penerima (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    jadwal_id INTEGER NOT NULL,
    karyawan_id INTEGER NOT NULL,
    karyawan_nama TEXT NOT NULL,
    divisi TEXT NOT NULL,
    masa_kerja_bulan INTEGER NOT NULL,
    upah_sebulan INTEGER NOT NULL,
    nominal INTEGER NOT NULL,
    payroll_id INTEGER
);
CREATE INDEX IF NOT EXISTS idx_thr_penerima_jadwal ON thr_penerima (jadwal_id);
CREATE INDEX IF NOT EXISTS idx_thr_penerima_karyawan ON thr_penerima (karyawan_id);
