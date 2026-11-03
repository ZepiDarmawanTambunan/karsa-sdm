//! Agregat dashboard: query hitung kompleks tetap di DALAM Repository
//! (diizinkan memakai query SeaORM di sini), bukan di handler.
use crate::repositories::{AbsensiRepository, CutiRepository, KaryawanRepository, LowonganRepository};
use sea_orm::DatabaseConnection;

#[derive(Clone)]
pub struct DashboardRepository {
    pub karyawan: KaryawanRepository,
    pub absensi: AbsensiRepository,
    pub cuti: CutiRepository,
    pub lowongan: LowonganRepository,
}
impl DashboardRepository {
    pub fn new(db: DatabaseConnection) -> Self {
        Self {
            karyawan: KaryawanRepository::new(db.clone()),
            absensi: AbsensiRepository::new(db.clone()),
            cuti: CutiRepository::new(db.clone()),
            lowongan: LowonganRepository::new(db),
        }
    }
}
