-- Migrasi berversi 017 (dialek MySQL 8): AUDIT LOG.
-- Satu baris per aksi penting yang ditulis lapisan Service/Handler
-- (ubah parameter, karyawan, akun, generate payroll, keputusan
-- persetujuan, komponen, kontrak, klaim, kasbon, impor).
-- pengguna_snapshot adalah TEKS nama pengguna saat aksi terjadi
-- (riwayat tidak berubah walau akun berubah/dinonaktifkan).
-- Penulisan audit TIDAK PERNAH menggagalkan aksi utama: kegagalan
-- tulis hanya dicatat ke stderr server (lihat services/audit.rs).
CREATE TABLE IF NOT EXISTS audit_log (
    id INT NOT NULL AUTO_INCREMENT PRIMARY KEY,
    dibuat_pada VARCHAR(30) NOT NULL,
    pengguna_id INT NULL,
    pengguna_snapshot VARCHAR(150) NULL,
    aksi VARCHAR(64) NOT NULL,
    entitas VARCHAR(48) NOT NULL,
    entitas_id INT NULL,
    ringkasan TEXT NOT NULL,
    KEY idx_audit_entitas (entitas, dibuat_pada),
    KEY idx_audit_dibuat (dibuat_pada)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;
