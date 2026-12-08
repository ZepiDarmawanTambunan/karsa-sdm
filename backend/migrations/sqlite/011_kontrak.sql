-- Migrasi berversi 011 (dialek SQLite): KONTRAK KERJA (Rancangan
-- Bab 6 & 11). Gaji/jabatan/divisi disimpan sebagai SNAPSHOT teks &
-- angka saat kontrak dibuat. Perpanjangan membuat BARIS BARU yang
-- tertaut (kontrak_sebelumnya_id) dan baris lama berstatus
-- Diperpanjang — kontrak tidak dihapus. Kompensasi PKWT dihitung
-- server saat kontrak berakhir dan disimpan sebagai snapshot
-- (kompensasi_snapshot); halaman menampilkan estimasi live dengan
-- rumus yang sama: (masa kerja bulan / pembagi parameter) x upah.
CREATE TABLE IF NOT EXISTS kontrak (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    karyawan_id INTEGER NOT NULL,
    jenis TEXT NOT NULL,
    nomor_kontrak TEXT NOT NULL,
    tanggal_mulai TEXT NOT NULL,
    tanggal_selesai TEXT,
    masa_percobaan_bulan INTEGER,
    gaji_pokok_snapshot INTEGER NOT NULL DEFAULT 0,
    jabatan_snapshot TEXT,
    divisi_snapshot TEXT,
    nama_snapshot TEXT,
    status TEXT NOT NULL DEFAULT 'Berjalan',
    kontrak_sebelumnya_id INTEGER,
    kompensasi_snapshot INTEGER,
    catatan TEXT,
    dibuat_pada TEXT NOT NULL,
    diubah_pada TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_kontrak_karyawan ON kontrak (karyawan_id);
CREATE INDEX IF NOT EXISTS idx_kontrak_selesai ON kontrak (tanggal_selesai);
