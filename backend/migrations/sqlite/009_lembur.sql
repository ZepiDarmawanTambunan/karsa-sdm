-- Migrasi berversi 009 (dialek SQLite): LEMBUR (Rancangan Bab 5
-- & 11). Jam & upah disimpan sebagai SNAPSHOT hasil hitung saat
-- pengajuan dibuat/direalisasikan — perubahan parameter sesudahnya
-- tidak mengubah pengajuan lama. Status mengikuti alur persetujuan
-- berjenjang (migrasi 012): MENUNGGU_ATASAN / MENUNGGU_HR /
-- Disetujui / Ditolak / Dibatalkan. Lembur yang Disetujui otomatis
-- menjadi komponen OTOMATIS "Upah Lembur" pada generate payroll
-- periode tanggalnya (flag masuk_payroll + payroll_id penanda).
CREATE TABLE IF NOT EXISTS lembur (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    karyawan_id INTEGER NOT NULL,
    tanggal TEXT NOT NULL,
    jam_mulai TEXT NOT NULL,
    jam_selesai TEXT NOT NULL,
    jenis TEXT NOT NULL,
    alasan TEXT NOT NULL DEFAULT '',
    status TEXT NOT NULL DEFAULT 'MENUNGGU_HR',
    total_jam REAL NOT NULL DEFAULT 0,
    upah_sejam_snapshot INTEGER NOT NULL DEFAULT 0,
    dasar_upah_snapshot INTEGER NOT NULL DEFAULT 0,
    total_upah INTEGER NOT NULL DEFAULT 0,
    pola_snapshot TEXT,
    masuk_payroll INTEGER NOT NULL DEFAULT 0,
    payroll_id INTEGER,
    nama_snapshot TEXT,
    divisi_snapshot TEXT,
    dibuat_pada TEXT NOT NULL,
    diubah_pada TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_lembur_karyawan ON lembur (karyawan_id, tanggal);
CREATE TABLE IF NOT EXISTS lembur_segm (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    lembur_id INTEGER NOT NULL,
    pengali REAL NOT NULL,
    jam REAL NOT NULL,
    jumlah INTEGER NOT NULL,
    urutan INTEGER NOT NULL DEFAULT 0
);
CREATE INDEX IF NOT EXISTS idx_lembur_segm ON lembur_segm (lembur_id, urutan);
