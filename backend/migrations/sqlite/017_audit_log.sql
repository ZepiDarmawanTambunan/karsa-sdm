-- Migrasi berversi 017 (dialek SQLite): AUDIT LOG.
-- Lihat berkas MySQL untuk penjelasan lengkap.
CREATE TABLE IF NOT EXISTS audit_log (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    dibuat_pada TEXT NOT NULL,
    pengguna_id INTEGER,
    pengguna_snapshot TEXT,
    aksi TEXT NOT NULL,
    entitas TEXT NOT NULL,
    entitas_id INTEGER,
    ringkasan TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_audit_entitas ON audit_log (entitas, dibuat_pada);
CREATE INDEX IF NOT EXISTS idx_audit_dibuat ON audit_log (dibuat_pada);
