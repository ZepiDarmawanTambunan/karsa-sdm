pub mod absensi;
pub mod auth;
pub mod dokumen;
pub mod cuti;
pub mod dashboard;
pub mod jam_kerja;
pub mod karyawan;
pub mod kinerja;
pub mod payroll;
pub mod pengguna;
pub mod perjalanan;
pub mod rekrutmen;
pub mod parameter;
pub mod komponen;
pub mod lembur;
pub mod kalender;
pub mod kontrak;

use crate::repositories::KaryawanRepository;
use crate::AppState;

/// Helper bersama: nama karyawan via Repository (handler tak menulis query).
pub async fn nama_karyawan(st: &AppState, id: i32) -> String {
    KaryawanRepository::new(st.db.clone()).find_by_id(id).await.ok().flatten().map(|k| k.nama).unwrap_or_default()
}
