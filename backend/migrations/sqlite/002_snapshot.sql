-- Migrasi berversi 002 (dialek SQLite): kolom SNAPSHOT untuk catatan
-- riwayat/transaksional. Prinsipnya: relasi (id) tetap disimpan untuk
-- tautan/filter, tetapi atribut master yang bisa berubah (nama, divisi,
-- jabatan, judul lowongan) DISALIN sebagai teks saat catatan dibuat,
-- supaya riwayat tidak berubah tampilannya ketika data master berubah.
-- Kolom nullable agar baris lama aman; baris lama di-backfill dari data
-- master SAAT MIGRASI BERJALAN (nilai awal yang paling masuk akal).
ALTER TABLE payroll ADD COLUMN nama_snapshot TEXT;
ALTER TABLE payroll ADD COLUMN divisi_snapshot TEXT;
ALTER TABLE payroll ADD COLUMN jabatan_snapshot TEXT;
ALTER TABLE cuti ADD COLUMN nama_snapshot TEXT;
ALTER TABLE cuti ADD COLUMN divisi_snapshot TEXT;
ALTER TABLE absensi ADD COLUMN nama_snapshot TEXT;
ALTER TABLE absensi ADD COLUMN divisi_snapshot TEXT;
ALTER TABLE kinerja ADD COLUMN nama_snapshot TEXT;
ALTER TABLE kinerja ADD COLUMN divisi_snapshot TEXT;
ALTER TABLE kinerja ADD COLUMN jabatan_snapshot TEXT;
ALTER TABLE kandidat ADD COLUMN posisi_snapshot TEXT;
UPDATE payroll SET nama_snapshot = (SELECT nama FROM karyawan WHERE karyawan.id = payroll.karyawan_id), divisi_snapshot = (SELECT divisi FROM karyawan WHERE karyawan.id = payroll.karyawan_id), jabatan_snapshot = (SELECT jabatan FROM karyawan WHERE karyawan.id = payroll.karyawan_id) WHERE nama_snapshot IS NULL;
UPDATE cuti SET nama_snapshot = (SELECT nama FROM karyawan WHERE karyawan.id = cuti.karyawan_id), divisi_snapshot = (SELECT divisi FROM karyawan WHERE karyawan.id = cuti.karyawan_id) WHERE nama_snapshot IS NULL;
UPDATE absensi SET nama_snapshot = (SELECT nama FROM karyawan WHERE karyawan.id = absensi.karyawan_id), divisi_snapshot = (SELECT divisi FROM karyawan WHERE karyawan.id = absensi.karyawan_id) WHERE nama_snapshot IS NULL;
UPDATE kinerja SET nama_snapshot = (SELECT nama FROM karyawan WHERE karyawan.id = kinerja.karyawan_id), divisi_snapshot = (SELECT divisi FROM karyawan WHERE karyawan.id = kinerja.karyawan_id), jabatan_snapshot = (SELECT jabatan FROM karyawan WHERE karyawan.id = kinerja.karyawan_id) WHERE nama_snapshot IS NULL;
UPDATE kandidat SET posisi_snapshot = (SELECT posisi FROM lowongan WHERE lowongan.id = kandidat.lowongan_id) WHERE posisi_snapshot IS NULL;
