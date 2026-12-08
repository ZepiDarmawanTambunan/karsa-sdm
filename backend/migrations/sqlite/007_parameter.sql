-- Migrasi berversi 007 (dialek SQLite): PENGATURAN PARAMETER berversi
-- + tabel referensi pajak sebagai DATA (Rancangan Bab 3 & 11).
-- parameter_sistem: setiap perubahan membuat BARIS VERSI BARU (baris
-- lama tidak ditimpa) agar perhitungan periode lama dapat diaudit dan
-- slip lama tidak berubah. Nilai efektif pada suatu tanggal = baris
-- aktif dengan berlaku_mulai terbaru yang <= tanggal itu.
-- Tabel ref_* diisi oleh seed aplikasi (services/seed_referensi.rs)
-- dari Lampiran PP 58/2023 jo. PMK 168/2023 — BUKAN hardcode di rumus.
CREATE TABLE IF NOT EXISTS parameter_sistem (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    kunci TEXT NOT NULL,
    nilai TEXT NOT NULL,
    satuan TEXT NOT NULL DEFAULT '',
    kelompok TEXT NOT NULL DEFAULT '',
    label TEXT NOT NULL DEFAULT '',
    jenis TEXT NOT NULL DEFAULT 'KEBIJAKAN',
    nilai_regulasi TEXT,
    sumber_regulasi TEXT,
    min_sah REAL,
    maks_sah REAL,
    berlaku_mulai TEXT NOT NULL,
    alasan TEXT,
    aktif INTEGER NOT NULL DEFAULT 1,
    diubah_oleh_id INTEGER,
    diubah_oleh_nama TEXT,
    dibuat_pada TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_parameter_kunci ON parameter_sistem (kunci, berlaku_mulai);
CREATE TABLE IF NOT EXISTS ref_ptkp (
    status_ptkp TEXT NOT NULL PRIMARY KEY,
    nilai_tahunan INTEGER NOT NULL,
    kategori_ter TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS ref_tarif_pasal17 (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    batas_bawah INTEGER NOT NULL,
    batas_atas INTEGER,
    tarif_persen REAL NOT NULL
);
CREATE TABLE IF NOT EXISTS ref_tarif_ter (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    kategori TEXT NOT NULL,
    batas_bawah INTEGER NOT NULL,
    batas_atas INTEGER,
    tarif_persen REAL NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_ref_ter_kategori ON ref_tarif_ter (kategori, batas_bawah);
