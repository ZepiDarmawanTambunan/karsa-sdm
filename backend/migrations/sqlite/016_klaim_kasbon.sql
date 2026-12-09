-- Migrasi berversi 016 (dialek SQLite): KLAIM (reimbursement)
-- & KASBON (pinjaman karyawan). Lihat berkas MySQL untuk
-- penjelasan lengkap.
CREATE TABLE IF NOT EXISTS kategori_klaim (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    nama TEXT NOT NULL,
    aktif INTEGER NOT NULL DEFAULT 1,
    dibuat_pada TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS klaim (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    karyawan_id INTEGER NOT NULL,
    kategori_id INTEGER,
    kategori_snapshot TEXT NOT NULL,
    tanggal TEXT NOT NULL,
    nominal INTEGER NOT NULL,
    keterangan TEXT,
    status TEXT NOT NULL,
    masuk_payroll INTEGER NOT NULL DEFAULT 0,
    payroll_id INTEGER,
    nama_snapshot TEXT,
    divisi_snapshot TEXT,
    dibuat_pada TEXT NOT NULL,
    diubah_pada TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_klaim_karyawan ON klaim (karyawan_id);
CREATE INDEX IF NOT EXISTS idx_klaim_payroll ON klaim (status, masuk_payroll, tanggal);
CREATE TABLE IF NOT EXISTS kasbon (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    karyawan_id INTEGER NOT NULL,
    tanggal TEXT NOT NULL,
    nominal INTEGER NOT NULL,
    cicilan_per_bulan INTEGER NOT NULL,
    status TEXT NOT NULL DEFAULT 'AKTIF',
    keterangan TEXT,
    nama_snapshot TEXT,
    divisi_snapshot TEXT,
    dibuat_pada TEXT NOT NULL,
    diubah_pada TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_kasbon_karyawan ON kasbon (karyawan_id, status);
CREATE TABLE IF NOT EXISTS kasbon_pembayaran (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    kasbon_id INTEGER NOT NULL,
    payroll_id INTEGER NOT NULL,
    nominal INTEGER NOT NULL,
    dibuat_pada TEXT NOT NULL,
    UNIQUE (kasbon_id, payroll_id)
);
CREATE INDEX IF NOT EXISTS idx_kasbon_pembayaran_kasbon ON kasbon_pembayaran (kasbon_id);
