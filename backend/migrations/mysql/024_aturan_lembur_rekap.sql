-- Migrasi berversi 024 (dialek MySQL 8): ATURAN LEMBUR (perintah
-- lembur/SPL digital, realisasi, durasi dibayar) + REKAP ABSENSI
-- (snapshot toleransi jadwal).
--
-- 1) perintah_lembur: perintah lembur tertulis (SPL) dari atasan/HR
--    untuk satu karyawan pada satu tanggal, dengan jam rencana.
--    Status AKTIF -> TERPAKAI (pengajuan tertaut mencapai status
--    akhir) atau DIBATALKAN (diubah status, tidak dihapus — riwayat
--    perintah tetap dapat diaudit). dibuat_oleh_nama adalah snapshot
--    teks nama pembuat.
-- 2) lembur.perintah_id: tautan pengajuan ke perintah (NULL = tanpa
--    perintah; wajib di mode PERINTAH, opsional di HIBRIDA,
--    diabaikan di PENGAJUAN).
--    lembur.realisasi_mulai/realisasi_selesai: jam aktual pelaksanaan
--    yang diisi pemilik pengajuan/atasannya sebelum status akhir.
--    lembur.durasi_*_menit: transparansi hitungan bayar —
--    durasi_dibayar = min(realisasi bila ada, rencana), lalu aturan
--    minimum & pembulatan parameter; total_jam & total_upah snapshot
--    selalu mengikuti durasi_dibayar.
-- 3) hari_libur.lembur_berlaku: perusahaan menetapkan hari libur
--    tertentu BUKAN hari lembur (0) — pengajuan lembur pada tanggal
--    itu ditolak di semua mode. Bawaan 1 (berlaku).
-- 4) absensi.jadwal_toleransi_snapshot: toleransi_menit pola/shift
--    yang berlaku saat check-in, disalin bersama snapshot jadwal
--    lain (migrasi 004) agar rekap keterlambatan historis tidak
--    berubah saat pola diubah. NULL untuk baris lama sebelum
--    migrasi ini: rekap menghitungnya dengan toleransi 0.
CREATE TABLE perintah_lembur (
    id INT AUTO_INCREMENT PRIMARY KEY,
    karyawan_id INT NOT NULL,
    tanggal VARCHAR(10) NOT NULL,
    jam_mulai_rencana VARCHAR(5) NOT NULL,
    jam_selesai_rencana VARCHAR(5) NOT NULL,
    tugas VARCHAR(500) NOT NULL DEFAULT '',
    dibuat_oleh_id INT NULL,
    dibuat_oleh_nama VARCHAR(150) NULL,
    status VARCHAR(20) NOT NULL DEFAULT 'AKTIF',
    dibuat_pada VARCHAR(30) NOT NULL,
    diubah_pada VARCHAR(30) NOT NULL
);
ALTER TABLE lembur ADD COLUMN perintah_id INT NULL;
ALTER TABLE lembur ADD COLUMN realisasi_mulai VARCHAR(5) NULL;
ALTER TABLE lembur ADD COLUMN realisasi_selesai VARCHAR(5) NULL;
ALTER TABLE lembur ADD COLUMN durasi_rencana_menit INT NULL;
ALTER TABLE lembur ADD COLUMN durasi_realisasi_menit INT NULL;
ALTER TABLE lembur ADD COLUMN durasi_dibayar_menit INT NULL;
ALTER TABLE hari_libur ADD COLUMN lembur_berlaku TINYINT(1) NOT NULL DEFAULT 1;
ALTER TABLE absensi ADD COLUMN jadwal_toleransi_snapshot INT NULL;
