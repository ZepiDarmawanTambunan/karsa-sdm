-- Migrasi berversi 024 (dialek SQLite): ATURAN LEMBUR (perintah
-- lembur/SPL digital, realisasi, durasi dibayar) + REKAP ABSENSI
-- (snapshot toleransi jadwal). Lihat berkas MySQL untuk penjelasan
-- lengkap setiap kolom.
CREATE TABLE perintah_lembur (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    karyawan_id INTEGER NOT NULL,
    tanggal TEXT NOT NULL,
    jam_mulai_rencana TEXT NOT NULL,
    jam_selesai_rencana TEXT NOT NULL,
    tugas TEXT NOT NULL DEFAULT '',
    dibuat_oleh_id INTEGER NULL,
    dibuat_oleh_nama TEXT NULL,
    status TEXT NOT NULL DEFAULT 'AKTIF',
    dibuat_pada TEXT NOT NULL,
    diubah_pada TEXT NOT NULL
);
ALTER TABLE lembur ADD COLUMN perintah_id INTEGER NULL;
ALTER TABLE lembur ADD COLUMN realisasi_mulai TEXT NULL;
ALTER TABLE lembur ADD COLUMN realisasi_selesai TEXT NULL;
ALTER TABLE lembur ADD COLUMN durasi_rencana_menit INTEGER NULL;
ALTER TABLE lembur ADD COLUMN durasi_realisasi_menit INTEGER NULL;
ALTER TABLE lembur ADD COLUMN durasi_dibayar_menit INTEGER NULL;
ALTER TABLE hari_libur ADD COLUMN lembur_berlaku INTEGER NOT NULL DEFAULT 1;
ALTER TABLE absensi ADD COLUMN jadwal_toleransi_snapshot INTEGER NULL;
