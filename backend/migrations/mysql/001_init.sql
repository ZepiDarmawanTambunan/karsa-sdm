-- Migrasi berversi 001 (dialek MySQL 8): skema awal KARSA SDM.
-- Dijalankan oleh runner migrasi eksplisit di src/db.rs (folder dipilih
-- dari skema DATABASE_URL) dan dicatat di tabel schema_migrations.
-- TIDAK ada sinkronisasi skema otomatis dari entity SeaORM.
-- Tanggal/jam tetap VARCHAR agar perilaku identik dengan varian SQLite
-- (aplikasi memformat tanggal sebagai teks ISO di lapisan Service).
CREATE TABLE IF NOT EXISTS users (
    id INT NOT NULL AUTO_INCREMENT PRIMARY KEY,
    nama VARCHAR(255) NOT NULL,
    email VARCHAR(255) NOT NULL UNIQUE,
    password_hash VARCHAR(255) NOT NULL,
    peran VARCHAR(100) NOT NULL,
    karyawan_id INT NULL
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;
CREATE TABLE IF NOT EXISTS karyawan (
    id INT NOT NULL AUTO_INCREMENT PRIMARY KEY,
    nama VARCHAR(255) NOT NULL,
    email VARCHAR(255) NOT NULL,
    telepon VARCHAR(50) NOT NULL DEFAULT '',
    divisi VARCHAR(100) NOT NULL,
    jabatan VARCHAR(150) NOT NULL,
    status VARCHAR(50) NOT NULL DEFAULT 'Aktif',
    tanggal_masuk VARCHAR(10) NOT NULL,
    gaji_pokok BIGINT NOT NULL DEFAULT 0
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;
CREATE TABLE IF NOT EXISTS absensi (
    id INT NOT NULL AUTO_INCREMENT PRIMARY KEY,
    karyawan_id INT NOT NULL,
    tanggal VARCHAR(10) NOT NULL,
    jam_masuk VARCHAR(5) NULL,
    jam_keluar VARCHAR(5) NULL,
    status VARCHAR(50) NOT NULL,
    lembur_jam DOUBLE NOT NULL DEFAULT 0
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;
CREATE TABLE IF NOT EXISTS cuti (
    id INT NOT NULL AUTO_INCREMENT PRIMARY KEY,
    karyawan_id INT NOT NULL,
    jenis VARCHAR(100) NOT NULL,
    tanggal_mulai VARCHAR(10) NOT NULL,
    tanggal_selesai VARCHAR(10) NOT NULL,
    alasan TEXT NOT NULL,
    status VARCHAR(50) NOT NULL DEFAULT 'Menunggu'
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;
CREATE TABLE IF NOT EXISTS payroll (
    id INT NOT NULL AUTO_INCREMENT PRIMARY KEY,
    karyawan_id INT NOT NULL,
    periode VARCHAR(7) NOT NULL,
    gaji_pokok BIGINT NOT NULL,
    tunjangan BIGINT NOT NULL,
    bpjs_kesehatan BIGINT NOT NULL,
    bpjs_ketenagakerjaan BIGINT NOT NULL,
    pph21 BIGINT NOT NULL,
    gaji_bersih BIGINT NOT NULL,
    status VARCHAR(50) NOT NULL DEFAULT 'Proses'
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;
CREATE TABLE IF NOT EXISTS lowongan (
    id INT NOT NULL AUTO_INCREMENT PRIMARY KEY,
    posisi VARCHAR(200) NOT NULL,
    divisi VARCHAR(100) NOT NULL,
    penempatan VARCHAR(150) NOT NULL DEFAULT '',
    status VARCHAR(50) NOT NULL DEFAULT 'Aktif'
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;
CREATE TABLE IF NOT EXISTS kandidat (
    id INT NOT NULL AUTO_INCREMENT PRIMARY KEY,
    nama VARCHAR(255) NOT NULL,
    email VARCHAR(255) NOT NULL,
    telepon VARCHAR(50) NOT NULL DEFAULT '',
    lowongan_id INT NOT NULL,
    tahap VARCHAR(50) NOT NULL DEFAULT 'Melamar',
    waktu_wawancara VARCHAR(30) NULL
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;
CREATE TABLE IF NOT EXISTS kinerja (
    id INT NOT NULL AUTO_INCREMENT PRIMARY KEY,
    karyawan_id INT NOT NULL,
    periode VARCHAR(7) NOT NULL,
    skor INT NOT NULL,
    catatan TEXT NOT NULL
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;
CREATE TABLE IF NOT EXISTS onboarding (
    id INT NOT NULL AUTO_INCREMENT PRIMARY KEY,
    nama VARCHAR(255) NOT NULL,
    tahap_persen INT NOT NULL DEFAULT 0,
    tugas TEXT NOT NULL
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;
