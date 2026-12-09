//! Lapisan Repository — SATU-SATUNYA tempat query SeaORM/sqlx aplikasi.
//! Handler dan Service tidak menulis query di sini; mereka memanggil
//! fungsi Repository di bawah ini.
pub mod absensi;
pub mod cuti;
pub mod dokumen;
pub mod dashboard;
pub mod jam_kerja;
pub mod karyawan;
pub mod kinerja;
pub mod onboarding;
pub mod payroll;
pub mod perjalanan;
pub mod rekrutmen;
pub mod roster;
pub mod user;
pub mod parameter;
pub mod komponen;
pub mod lembur;
pub mod kalender;
pub mod kontrak;
pub mod upah;
pub mod karier;
pub mod klaim;
pub mod audit;

pub use absensi::AbsensiRepository;
pub use cuti::CutiRepository;
pub use dokumen::DokumenRepository;
pub use dashboard::DashboardRepository;
pub use jam_kerja::JamKerjaRepository;
pub use karyawan::KaryawanRepository;
pub use roster::RosterRepository;
pub use kinerja::KinerjaRepository;
pub use onboarding::OnboardingRepository;
pub use payroll::PayrollRepository;
pub use perjalanan::PerjalananRepository;
pub use rekrutmen::{KandidatRepository, LowonganRepository};
pub use user::UserRepository;
pub use parameter::ParameterRepository;
pub use komponen::KomponenRepository;
pub use lembur::LemburRepository;
pub use kalender::KalenderRepository;
pub use kontrak::KontrakRepository;
pub use upah::UpahMinimumRepository;
pub use karier::KarierRepository;
pub use klaim::KlaimRepository;
pub use audit::AuditRepository;
