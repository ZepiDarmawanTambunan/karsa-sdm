-- Migrasi berversi 001 (dialek SQLite): skema awal KARSA SDM.
-- Dijalankan oleh runner migrasi eksplisit di src/db.rs (folder dipilih
-- dari skema DATABASE_URL; varian MySQL ada di migrations/mysql/) dan
-- dicatat di tabel schema_migrations (versi + waktu terapan). TIDAK ada
-- sinkronisasi skema otomatis dari entity SeaORM.
CREATE TABLE IF NOT EXISTS users (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    nama TEXT NOT NULL,
    email TEXT NOT NULL UNIQUE,
    password_hash TEXT NOT NULL,
    peran TEXT NOT NULL,
    karyawan_id INTEGER
);
CREATE TABLE IF NOT EXISTS karyawan (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    nama TEXT NOT NULL,
    email TEXT NOT NULL,
    telepon TEXT NOT NULL DEFAULT '',
    divisi TEXT NOT NULL,
    jabatan TEXT NOT NULL,
    status TEXT NOT NULL DEFAULT 'Aktif',
    tanggal_masuk TEXT NOT NULL,
    gaji_pokok INTEGER NOT NULL DEFAULT 0
);
CREATE TABLE IF NOT EXISTS absensi (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    karyawan_id INTEGER NOT NULL,
    tanggal TEXT NOT NULL,
    jam_masuk TEXT,
    jam_keluar TEXT,
    status TEXT NOT NULL,
    lembur_jam REAL NOT NULL DEFAULT 0
);
CREATE TABLE IF NOT EXISTS cuti (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    karyawan_id INTEGER NOT NULL,
    jenis TEXT NOT NULL,
    tanggal_mulai TEXT NOT NULL,
    tanggal_selesai TEXT NOT NULL,
    alasan TEXT NOT NULL DEFAULT '',
    status TEXT NOT NULL DEFAULT 'Menunggu'
);
CREATE TABLE IF NOT EXISTS payroll (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    karyawan_id INTEGER NOT NULL,
    periode TEXT NOT NULL,
    gaji_pokok INTEGER NOT NULL,
    tunjangan INTEGER NOT NULL,
    bpjs_kesehatan INTEGER NOT NULL,
    bpjs_ketenagakerjaan INTEGER NOT NULL,
    pph21 INTEGER NOT NULL,
    gaji_bersih INTEGER NOT NULL,
    status TEXT NOT NULL DEFAULT 'Proses'
);
CREATE TABLE IF NOT EXISTS lowongan (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    posisi TEXT NOT NULL,
    divisi TEXT NOT NULL,
    penempatan TEXT NOT NULL DEFAULT '',
    status TEXT NOT NULL DEFAULT 'Aktif'
);
CREATE TABLE IF NOT EXISTS kandidat (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    nama TEXT NOT NULL,
    email TEXT NOT NULL,
    telepon TEXT NOT NULL DEFAULT '',
    lowongan_id INTEGER NOT NULL,
    tahap TEXT NOT NULL DEFAULT 'Melamar',
    waktu_wawancara TEXT
);
CREATE TABLE IF NOT EXISTS kinerja (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    karyawan_id INTEGER NOT NULL,
    periode TEXT NOT NULL,
    skor INTEGER NOT NULL,
    catatan TEXT NOT NULL DEFAULT ''
);
CREATE TABLE IF NOT EXISTS onboarding (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    nama TEXT NOT NULL,
    tahap_persen INTEGER NOT NULL DEFAULT 0,
    tugas TEXT NOT NULL DEFAULT ''
);
