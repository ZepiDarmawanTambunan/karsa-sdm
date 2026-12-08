-- Migrasi berversi 008 (dialek SQLite): PAYROLL RESMI (Rancangan
-- Bab 4 & 11). Karyawan mendapat kolom perpajakan/BPJS; komponen gaji
-- menjadi DATA (definisi + penugasan per karyawan dengan override);
-- payroll menyimpan hasil resmi + snapshot konteks perhitungan;
-- payroll_detail menyimpan rincian per baris (snapshot teks & angka)
-- agar riwayat tidak berubah saat master/parameter berubah.
ALTER TABLE karyawan ADD COLUMN status_ptkp TEXT NOT NULL DEFAULT 'TK/0';
ALTER TABLE karyawan ADD COLUMN npwp TEXT;
ALTER TABLE karyawan ADD COLUMN kelas_risiko_jkk INTEGER;
ALTER TABLE karyawan ADD COLUMN ikut_bpjs_kes INTEGER NOT NULL DEFAULT 1;
ALTER TABLE karyawan ADD COLUMN ikut_bpjs_tk INTEGER NOT NULL DEFAULT 1;
ALTER TABLE karyawan ADD COLUMN nama_bank TEXT;
ALTER TABLE karyawan ADD COLUMN rekening_bank TEXT;
CREATE TABLE IF NOT EXISTS komponen_gaji (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    nama TEXT NOT NULL,
    jenis TEXT NOT NULL,
    basis TEXT NOT NULL,
    nilai_persen REAL,
    nilai_nominal INTEGER,
    kena_pajak INTEGER NOT NULL DEFAULT 1,
    masuk_dasar_bpjs INTEGER NOT NULL DEFAULT 0,
    tetap INTEGER NOT NULL DEFAULT 0,
    aktif INTEGER NOT NULL DEFAULT 1,
    dibuat_pada TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS karyawan_komponen (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    karyawan_id INTEGER NOT NULL,
    komponen_id INTEGER NOT NULL,
    nilai_persen_override REAL,
    nilai_nominal_override INTEGER,
    aktif INTEGER NOT NULL DEFAULT 1,
    UNIQUE (karyawan_id, komponen_id)
);
ALTER TABLE payroll ADD COLUMN bruto_pajak INTEGER NOT NULL DEFAULT 0;
ALTER TABLE payroll ADD COLUMN total_beban_perusahaan INTEGER NOT NULL DEFAULT 0;
ALTER TABLE payroll ADD COLUMN status_ptkp_snapshot TEXT;
ALTER TABLE payroll ADD COLUMN kategori_ter_snapshot TEXT;
ALTER TABLE payroll ADD COLUMN tarif_ter_snapshot REAL;
ALTER TABLE payroll ADD COLUMN bulan_terakhir INTEGER NOT NULL DEFAULT 0;
ALTER TABLE payroll ADD COLUMN versi_parameter_snapshot TEXT;
CREATE TABLE IF NOT EXISTS payroll_detail (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    payroll_id INTEGER NOT NULL,
    nama_snapshot TEXT NOT NULL,
    jenis TEXT NOT NULL,
    jumlah INTEGER NOT NULL,
    urutan INTEGER NOT NULL DEFAULT 0,
    keterangan TEXT
);
CREATE INDEX IF NOT EXISTS idx_payroll_detail ON payroll_detail (payroll_id, urutan);
-- Baris payroll LAMA (rumus contoh) diberi satu baris penanda agar
-- halaman slip tetap dapat dirender jujur sebagai perhitungan lama.
-- Baris lama TIDAK dihitung ulang.
INSERT INTO payroll_detail (payroll_id, nama_snapshot, jenis, jumlah, urutan, keterangan)
SELECT id, 'Gaji bersih (perhitungan contoh lama)', 'INFO', gaji_bersih, 99,
       'Dihitung dengan rumus contoh sebelum payroll resmi (migrasi 008)'
FROM payroll;
