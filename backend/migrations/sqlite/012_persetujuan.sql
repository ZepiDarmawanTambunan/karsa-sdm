-- Migrasi berversi 012 (dialek SQLite): PERSETUJUAN BERJENJANG
-- (Rancangan Bab 7 & 11). karyawan.atasan_id menunjuk karyawan
-- atasan langsung (nullable — tanpa atasan, pengajuan langsung ke
-- tingkat HR). Status pengajuan lama "Menunggu" dipetakan ke
-- MENUNGGU_HR di sini; penyesuaian ke MENUNGGU_ATASAN untuk
-- karyawan yang punya atasan dilakukan SATU KALI oleh langkah data
-- aplikasi (services/seed_referensi.rs) setelah atasan seed terisi,
-- ditandai lewat tabel penanda_migrasi_data agar tidak mengulang
-- baris yang sudah maju tingkat secara sah.
ALTER TABLE karyawan ADD COLUMN atasan_id INTEGER;
UPDATE cuti SET status = 'MENUNGGU_HR' WHERE status = 'Menunggu';
UPDATE perjalanan_dinas SET status = 'MENUNGGU_HR' WHERE status = 'Menunggu';
CREATE TABLE IF NOT EXISTS penanda_migrasi_data (
    kunci TEXT NOT NULL PRIMARY KEY,
    dijalankan_pada TEXT NOT NULL
);
