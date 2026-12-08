-- Migrasi berversi 010 (dialek SQLite): KALENDER LIBUR + MASTER
-- JENIS CUTI + SALDO CUTI (Rancangan Bab 6 & 11).
-- hari_libur: data awal 2026 diisi seed aplikasi dari SKB 3 Menteri
-- (dapat diubah Admin HR) — dipakai penentuan hari libur lembur.
-- jenis_cuti: master sebagai DATA (bukan enum hardcode), diisi seed
-- aplikasi. Pengajuan cuti menyimpan jenis_cuti_id + kolom jenis
-- TEKS snapshot seperti sebelumnya (riwayat tidak berubah).
-- saldo_cuti: kuota per karyawan per jenis per tahun; sisa dihitung
-- (kuota_awal + dibawa - terpakai), tidak disimpan.
CREATE TABLE IF NOT EXISTS hari_libur (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    tanggal TEXT NOT NULL,
    nama TEXT NOT NULL,
    jenis TEXT NOT NULL DEFAULT 'NASIONAL',
    sumber TEXT,
    aktif INTEGER NOT NULL DEFAULT 1
);
CREATE INDEX IF NOT EXISTS idx_hari_libur_tanggal ON hari_libur (tanggal);
CREATE TABLE IF NOT EXISTS jenis_cuti (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    kode TEXT NOT NULL UNIQUE,
    nama TEXT NOT NULL,
    kuota_hari REAL,
    satuan_kuota TEXT NOT NULL DEFAULT 'HARI',
    berbayar INTEGER NOT NULL DEFAULT 1,
    butuh_lampiran INTEGER NOT NULL DEFAULT 0,
    kategori_lampiran TEXT,
    khusus_gender TEXT,
    pengurang_kuota_tahunan INTEGER NOT NULL DEFAULT 0,
    aktif INTEGER NOT NULL DEFAULT 1,
    urutan INTEGER NOT NULL DEFAULT 0
);
CREATE TABLE IF NOT EXISTS saldo_cuti (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    karyawan_id INTEGER NOT NULL,
    jenis_cuti_id INTEGER NOT NULL,
    tahun INTEGER NOT NULL,
    kuota_awal REAL NOT NULL DEFAULT 0,
    dibawa REAL NOT NULL DEFAULT 0,
    terpakai REAL NOT NULL DEFAULT 0,
    UNIQUE (karyawan_id, jenis_cuti_id, tahun)
);
ALTER TABLE cuti ADD COLUMN jenis_cuti_id INTEGER;
ALTER TABLE cuti ADD COLUMN jumlah_hari REAL;
ALTER TABLE cuti ADD COLUMN saldo_dikonsumsi INTEGER NOT NULL DEFAULT 0;
