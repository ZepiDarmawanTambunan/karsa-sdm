use crate::auth::AuthUser;
use crate::repositories::AuditRepository;
use chrono::Local;

/// Audit log (migrasi 017). Ditulis dari lapisan Service/Handler
/// untuk aksi penting.
///
/// PILIHAN DESAIN (disengaja): kegagalan menulis audit TIDAK PERNAH
/// menggagalkan aksi utama. Audit bersifat catatan pendamping —
/// bila basis data menolak baris audit, aksi bisnis yang sah tidak
/// boleh ikut gagal; kegagalan hanya dicatat ke stderr server agar
/// operator bisa menelusurinya. Karena itu fungsi ini tidak
/// mengembalikan Result dan tidak pernah dipanggil dengan `?`.
pub async fn catat(
    repo: &AuditRepository,
    pelaku: Option<&AuthUser>,
    aksi: &str,
    entitas: &str,
    entitas_id: Option<i32>,
    ringkasan: String,
) {
    let sekarang = Local::now().format("%Y-%m-%dT%H:%M:%S").to_string();
    let (pid, pnama) = match pelaku {
        Some(u) => (Some(u.id), Some(u.nama.as_str())),
        None => (None, None),
    };
    if let Err(e) = repo.catat(pid, pnama, aksi, entitas, entitas_id, &ringkasan, &sekarang).await {
        eprintln!("[karsa-api] GAGAL menulis audit {aksi}/{entitas}: {e}");
    }
}
