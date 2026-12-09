use crate::entities::audit_log;
use sea_orm::*;

/// Repository audit log (migrasi 017). Hanya tulis & baca; baris
/// audit tidak diubah/dihapus lewat API.
#[derive(Clone)]
pub struct AuditRepository { db: DatabaseConnection }
impl AuditRepository {
    pub fn new(db: DatabaseConnection) -> Self { Self { db } }

    pub async fn catat(&self, pengguna_id: Option<i32>, pengguna_snapshot: Option<&str>, aksi: &str, entitas: &str, entitas_id: Option<i32>, ringkasan: &str, dibuat_pada: &str) -> Result<audit_log::Model, DbErr> {
        audit_log::ActiveModel {
            dibuat_pada: Set(dibuat_pada.to_string()),
            pengguna_id: Set(pengguna_id),
            pengguna_snapshot: Set(pengguna_snapshot.map(|s| s.to_string())),
            aksi: Set(aksi.to_string()), entitas: Set(entitas.to_string()),
            entitas_id: Set(entitas_id), ringkasan: Set(ringkasan.to_string()),
            ..Default::default()
        }.insert(&self.db).await
    }

    /// Daftar terbaru dulu; filter entitas persis dan/atau teks
    /// bebas pada ringkasan/nama pelaku/aksi.
    pub async fn list(&self, entitas: Option<&str>, cari: Option<&str>, batas: i64) -> Result<Vec<audit_log::Model>, DbErr> {
        let mut q = audit_log::Entity::find();
        if let Some(e) = entitas { if !e.is_empty() { q = q.filter(audit_log::Column::Entitas.eq(e)); } }
        if let Some(c) = cari {
            if !c.is_empty() {
                let pola = format!("%{c}%");
                q = q.filter(
                    Condition::any()
                        .add(audit_log::Column::Ringkasan.like(pola.clone()))
                        .add(audit_log::Column::PenggunaSnapshot.like(pola.clone()))
                        .add(audit_log::Column::Aksi.like(pola)),
                );
            }
        }
        q.order_by_desc(audit_log::Column::Id).limit(Some(batas.max(1) as u64)).all(&self.db).await
    }

    /// Daftar entitas distinct yang pernah tercatat (untuk pemilih
    /// filter halaman audit) — dinamis dari data.
    pub async fn list_entitas(&self) -> Result<Vec<String>, DbErr> {
        let rows = audit_log::Entity::find().order_by_asc(audit_log::Column::Entitas).all(&self.db).await?;
        let mut out: Vec<String> = Vec::new();
        for r in rows { if !out.contains(&r.entitas) { out.push(r.entitas); } }
        Ok(out)
    }
}
