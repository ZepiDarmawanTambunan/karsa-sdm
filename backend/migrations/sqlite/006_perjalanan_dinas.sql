-- Migrasi berversi 006 (dialek SQLite): PERJALANAN DINAS —
-- pengajuan perjalanan dinas karyawan dengan rincian biaya.
-- total_biaya DIHITUNG SERVER saat pengajuan dibuat:
--   biaya_transport + biaya_penginapan + uang_harian x jumlah hari
--   inklusif (tanggal_berangkat s/d tanggal_kembali).
-- Riwayat menyimpan SNAPSHOT teks nama/divisi/jabatan karyawan saat
-- pengajuan dibuat (prinsip yang sama dengan migrasi 002): perubahan
-- master karyawan sesudahnya tidak mengubah riwayat perjalanan.
-- Pengajuan TIDAK dihapus: statusnya Menunggu/Disetujui/Ditolak.
-- Persetujuan membuat baris absensi berstatus "Dinas" (lihat service
-- perjalanan); lampiran dokumen memakai tabel dokumen (migrasi 005)
-- dengan pemilik_tipe = 'DINAS'.
CREATE TABLE IF NOT EXISTS perjalanan_dinas (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    karyawan_id INTEGER NOT NULL,
    tujuan TEXT NOT NULL,
    keperluan TEXT NOT NULL,
    tanggal_berangkat TEXT NOT NULL,
    tanggal_kembali TEXT NOT NULL,
    biaya_transport INTEGER NOT NULL DEFAULT 0,
    biaya_penginapan INTEGER NOT NULL DEFAULT 0,
    uang_harian INTEGER NOT NULL DEFAULT 0,
    total_biaya INTEGER NOT NULL DEFAULT 0,
    status TEXT NOT NULL DEFAULT 'Menunggu',
    nama_snapshot TEXT NULL,
    divisi_snapshot TEXT NULL,
    jabatan_snapshot TEXT NULL,
    dibuat_pada TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_perjalanan_karyawan ON perjalanan_dinas (karyawan_id);
CREATE INDEX IF NOT EXISTS idx_perjalanan_status ON perjalanan_dinas (status);
