-- Migrasi berversi 005 (dialek SQLite): DOKUMEN — metadata berkas
-- yang diunggah untuk karyawan / kandidat / cuti. Berkas fisik
-- disimpan di folder uploads dengan nama acak (UUID + ekstensi dari
-- magic bytes); tabel ini hanya menyimpan metadata + nama_simpan.
-- Dokumen TIDAK dihapus: dinonaktifkan (arsip, kolom aktif) dan
-- dapat dipulihkan; berkas fisik tetap disimpan.
CREATE TABLE IF NOT EXISTS dokumen (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    pemilik_tipe TEXT NOT NULL,
    pemilik_id INTEGER NOT NULL,
    kategori TEXT NOT NULL,
    nama_asli TEXT NOT NULL,
    nama_simpan TEXT NOT NULL,
    mime TEXT NOT NULL,
    ukuran INTEGER NOT NULL,
    diupload_oleh_id INTEGER NOT NULL,
    pengunggah_snapshot TEXT NOT NULL,
    aktif INTEGER NOT NULL DEFAULT 1,
    dibuat_pada TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_dokumen_pemilik ON dokumen (pemilik_tipe, pemilik_id);
