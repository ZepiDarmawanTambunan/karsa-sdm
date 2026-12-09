-- Migrasi berversi 023 (dialek MySQL 8): FOTO ABSENSI ONLINE
-- (absen masuk & absen keluar dengan foto kamera + GPS).
-- absensi.foto_masuk / foto_keluar: path relatif berkas foto di
-- folder unggahan (format "absensi/<uuid>.<ext>", ekstensi dari
-- magic bytes JPEG/PNG) yang disimpan endpoint self-service
-- POST /absensi/masuk-online & /absensi/keluar-online. NULL untuk
-- baris lama dan untuk absensi manual, dan NULL juga pada absensi
-- online bila parameter absensi.foto_wajib dimatikan Admin HR.
-- Foto absensi BUKAN dokumen: tidak dicatat di tabel dokumen dan
-- tidak tampil di Arsip Dokumen; pengambilan hanya lewat
-- GET /absensi/:id/foto/:jenis dengan otorisasi pemilik/atasan/
-- Admin HR/Manajer.
ALTER TABLE absensi ADD COLUMN foto_masuk VARCHAR(255) NULL;
ALTER TABLE absensi ADD COLUMN foto_keluar VARCHAR(255) NULL;
