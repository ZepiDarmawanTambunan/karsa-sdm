-- Migrasi berversi 004 (dialek SQLite): JAM KERJA — pola FIXED
-- (tetap) dan pola SHIFT, roster per karyawan per tanggal, serta
-- kolom SNAPSHOT jadwal pada catatan absensi.
-- Baris absensi lama di-backfill dengan pola tetap bawaan 08:00-17:00
-- (perilaku aturan lama memang hardcode 08:00).
CREATE TABLE IF NOT EXISTS jam_kerja (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    nama TEXT NOT NULL UNIQUE,
    tipe TEXT NOT NULL,
    jam_masuk TEXT NOT NULL,
    jam_keluar TEXT NOT NULL,
    lintas_hari INTEGER NOT NULL DEFAULT 0,
    toleransi_menit INTEGER NOT NULL DEFAULT 0,
    hari_kerja TEXT,
    aktif INTEGER NOT NULL DEFAULT 1
);
CREATE TABLE IF NOT EXISTS roster (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    karyawan_id INTEGER NOT NULL,
    tanggal TEXT NOT NULL,
    jam_kerja_id INTEGER NOT NULL,
    UNIQUE (karyawan_id, tanggal)
);
ALTER TABLE absensi ADD COLUMN jadwal_nama_snapshot TEXT;
ALTER TABLE absensi ADD COLUMN jadwal_masuk_snapshot TEXT;
ALTER TABLE absensi ADD COLUMN jadwal_keluar_snapshot TEXT;
ALTER TABLE absensi ADD COLUMN keterangan TEXT;
UPDATE absensi SET jadwal_nama_snapshot = 'Tetap (Senin-Jumat)', jadwal_masuk_snapshot = '08:00', jadwal_keluar_snapshot = '17:00' WHERE jadwal_nama_snapshot IS NULL;
