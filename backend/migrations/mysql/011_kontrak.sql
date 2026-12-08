-- Migrasi berversi 011 (dialek MySQL 8): KONTRAK KERJA (Rancangan
-- Bab 6 & 11). Gaji/jabatan/divisi disimpan sebagai SNAPSHOT teks &
-- angka saat kontrak dibuat. Perpanjangan membuat BARIS BARU yang
-- tertaut (kontrak_sebelumnya_id) dan baris lama berstatus
-- Diperpanjang — kontrak tidak dihapus. Kompensasi PKWT dihitung
-- server saat kontrak berakhir dan disimpan sebagai snapshot
-- (kompensasi_snapshot); halaman menampilkan estimasi live dengan
-- rumus yang sama: (masa kerja bulan / pembagi parameter) x upah.
CREATE TABLE IF NOT EXISTS kontrak (
    id INT NOT NULL AUTO_INCREMENT PRIMARY KEY,
    karyawan_id INT NOT NULL,
    jenis VARCHAR(8) NOT NULL,
    nomor_kontrak VARCHAR(64) NOT NULL,
    tanggal_mulai VARCHAR(10) NOT NULL,
    tanggal_selesai VARCHAR(10) NULL,
    masa_percobaan_bulan INT NULL,
    gaji_pokok_snapshot BIGINT NOT NULL DEFAULT 0,
    jabatan_snapshot VARCHAR(150) NULL,
    divisi_snapshot VARCHAR(100) NULL,
    nama_snapshot VARCHAR(150) NULL,
    status VARCHAR(16) NOT NULL DEFAULT 'Berjalan',
    kontrak_sebelumnya_id INT NULL,
    kompensasi_snapshot BIGINT NULL,
    catatan TEXT NULL,
    dibuat_pada VARCHAR(30) NOT NULL,
    diubah_pada VARCHAR(30) NOT NULL,
    KEY idx_kontrak_karyawan (karyawan_id),
    KEY idx_kontrak_selesai (tanggal_selesai)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;
