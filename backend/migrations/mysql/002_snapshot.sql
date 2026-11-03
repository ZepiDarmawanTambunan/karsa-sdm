-- Migrasi berversi 002 (dialek MySQL 8): kolom SNAPSHOT untuk catatan
-- riwayat/transaksional. Prinsipnya: relasi (id) tetap disimpan untuk
-- tautan/filter, tetapi atribut master yang bisa berubah (nama, divisi,
-- jabatan, judul lowongan) DISALIN sebagai teks saat catatan dibuat,
-- supaya riwayat tidak berubah tampilannya ketika data master berubah.
-- Kolom nullable agar baris lama aman; baris lama di-backfill dari data
-- master SAAT MIGRASI BERJALAN (nilai awal yang paling masuk akal).
ALTER TABLE payroll ADD COLUMN nama_snapshot VARCHAR(255) NULL;
ALTER TABLE payroll ADD COLUMN divisi_snapshot VARCHAR(100) NULL;
ALTER TABLE payroll ADD COLUMN jabatan_snapshot VARCHAR(150) NULL;
ALTER TABLE cuti ADD COLUMN nama_snapshot VARCHAR(255) NULL;
ALTER TABLE cuti ADD COLUMN divisi_snapshot VARCHAR(100) NULL;
ALTER TABLE absensi ADD COLUMN nama_snapshot VARCHAR(255) NULL;
ALTER TABLE absensi ADD COLUMN divisi_snapshot VARCHAR(100) NULL;
ALTER TABLE kinerja ADD COLUMN nama_snapshot VARCHAR(255) NULL;
ALTER TABLE kinerja ADD COLUMN divisi_snapshot VARCHAR(100) NULL;
ALTER TABLE kinerja ADD COLUMN jabatan_snapshot VARCHAR(150) NULL;
ALTER TABLE kandidat ADD COLUMN posisi_snapshot VARCHAR(200) NULL;
UPDATE payroll p JOIN karyawan k ON k.id = p.karyawan_id SET p.nama_snapshot = k.nama, p.divisi_snapshot = k.divisi, p.jabatan_snapshot = k.jabatan WHERE p.nama_snapshot IS NULL;
UPDATE cuti c JOIN karyawan k ON k.id = c.karyawan_id SET c.nama_snapshot = k.nama, c.divisi_snapshot = k.divisi WHERE c.nama_snapshot IS NULL;
UPDATE absensi a JOIN karyawan k ON k.id = a.karyawan_id SET a.nama_snapshot = k.nama, a.divisi_snapshot = k.divisi WHERE a.nama_snapshot IS NULL;
UPDATE kinerja j JOIN karyawan k ON k.id = j.karyawan_id SET j.nama_snapshot = k.nama, j.divisi_snapshot = k.divisi, j.jabatan_snapshot = k.jabatan WHERE j.nama_snapshot IS NULL;
UPDATE kandidat d JOIN lowongan l ON l.id = d.lowongan_id SET d.posisi_snapshot = l.posisi WHERE d.posisi_snapshot IS NULL;
