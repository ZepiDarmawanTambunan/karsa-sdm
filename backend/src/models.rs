use serde::{Deserialize, Serialize};

// ---------- Auth ----------
#[derive(Deserialize)]
pub struct LoginRequest { pub email: String, pub password: String }
#[derive(Serialize)]
pub struct UserPublic { pub id: i32, pub nama: String, pub email: String, pub peran: String }
#[derive(Serialize)]
pub struct LoginResponse { pub token: String, pub user: UserPublic }

// ---------- Pengguna (manajemen akun, khusus Admin HR) ----------
// Akun login TIDAK dibuat lewat register publik (keputusan user:
// "Biar admin yang buat akun nya"). Akun hanya dibuat Admin HR lewat
// POST /api/pengguna. password_hash TIDAK PERNAH masuk respons.
#[derive(Serialize)]
pub struct PenggunaResponse {
    pub id: i32, pub nama: String, pub email: String, pub peran: String,
    pub karyawan_id: Option<i32>, pub karyawan_nama: Option<String>, pub aktif: bool,
}
#[derive(Deserialize)]
pub struct PenggunaCreateInput {
    pub nama: String, pub email: String, pub password: String, pub peran: String,
    pub karyawan_id: Option<i32>,
}
#[derive(Deserialize)]
pub struct PenggunaUpdateInput {
    pub nama: String, pub email: String, pub peran: String,
    // PUT = penggantian penuh: karyawan_id null berarti lepas tautan.
    pub karyawan_id: Option<i32>,
}
#[derive(Deserialize)]
pub struct SandiBaruInput { pub sandi_baru: String }
#[derive(Deserialize)]
pub struct StatusAkunInput { pub aktif: bool }
#[derive(Deserialize)]
pub struct GantiSandiInput { pub sandi_lama: String, pub sandi_baru: String }

// ---------- Karyawan ----------
#[derive(Deserialize)]
pub struct KaryawanInput {
    pub nama: String, pub email: String, pub telepon: Option<String>,
    pub divisi: String, pub jabatan: String, pub status: Option<String>,
    pub tanggal_masuk: String, pub gaji_pokok: i64,
}
pub type KaryawanResponse = crate::entities::karyawan::Model;

// ---------- Absensi ----------
#[derive(Serialize)]
pub struct AbsensiResponse {
    pub id: i32, pub karyawan_id: i32, pub karyawan_nama: String, pub divisi: String, pub tanggal: String,
    pub jam_masuk: Option<String>, pub jam_keluar: Option<String>, pub status: String, pub lembur_jam: f64,
    // Snapshot jadwal yang berlaku saat check-in (migrasi 004).
    pub jadwal_nama: Option<String>, pub jadwal_masuk: Option<String>, pub jadwal_keluar: Option<String>,
    pub keterangan: Option<String>,
}

// ---------- Jam Kerja & Roster (fixed + shift, migrasi 004) ----------
pub type JamKerjaResponse = crate::entities::jam_kerja::Model;
#[derive(Deserialize)]
pub struct JamKerjaInput {
    pub nama: String, pub tipe: String, pub jam_masuk: String, pub jam_keluar: String,
    pub lintas_hari: Option<bool>, pub toleransi_menit: Option<i32>, pub hari_kerja: Option<String>,
}
#[derive(Deserialize)]
pub struct AktifInput { pub aktif: bool }
#[derive(Serialize)]
pub struct RosterResponse {
    pub id: i32, pub karyawan_id: i32, pub karyawan_nama: String, pub tanggal: String,
    pub jam_kerja_id: i32, pub jam_kerja_nama: String,
}
#[derive(Deserialize)]
pub struct RosterInput { pub karyawan_id: i32, pub tanggal: String, pub jam_kerja_id: i32 }
#[derive(Deserialize)]
pub struct KaryawanIdInput { pub karyawan_id: i32 }
#[derive(Serialize)]
pub struct RekapItem { pub status: String, pub jumlah: i64 }

// ---------- Cuti ----------
#[derive(Serialize)]
pub struct CutiResponse {
    pub id: i32, pub karyawan_id: i32, pub karyawan_nama: String, pub divisi: String, pub jenis: String,
    pub tanggal_mulai: String, pub tanggal_selesai: String, pub alasan: String, pub status: String,
}
#[derive(Deserialize)]
pub struct CutiInput { pub karyawan_id: i32, pub jenis: String, pub tanggal_mulai: String, pub tanggal_selesai: String, pub alasan: Option<String> }
#[derive(Deserialize)]
pub struct StatusInput { pub status: String }

// ---------- Perjalanan Dinas (migrasi 006) ----------
// total_biaya tidak diterima dari klien: dihitung server dari tiga
// komponen biaya dan jumlah hari inklusif (service perjalanan).
#[derive(Serialize)]
pub struct PerjalananResponse {
    pub id: i32, pub karyawan_id: i32, pub karyawan_nama: String, pub divisi: String, pub jabatan: String,
    pub tujuan: String, pub keperluan: String, pub tanggal_berangkat: String, pub tanggal_kembali: String,
    pub jumlah_hari: i64, pub biaya_transport: i64, pub biaya_penginapan: i64, pub uang_harian: i64,
    pub total_biaya: i64, pub status: String, pub dibuat_pada: String,
}
#[derive(Deserialize)]
pub struct PerjalananInput {
    pub karyawan_id: i32, pub tujuan: String, pub keperluan: String,
    pub tanggal_berangkat: String, pub tanggal_kembali: String,
    pub biaya_transport: i64, pub biaya_penginapan: i64, pub uang_harian: i64,
}

// ---------- Payroll ----------
#[derive(Serialize)]
pub struct PayrollResponse {
    pub id: i32, pub karyawan_id: i32, pub karyawan_nama: String, pub divisi: String, pub jabatan: String, pub periode: String,
    pub gaji_pokok: i64, pub tunjangan: i64, pub bpjs_kesehatan: i64, pub bpjs_ketenagakerjaan: i64,
    pub pph21: i64, pub gaji_bersih: i64, pub status: String,
}
#[derive(Deserialize)]
pub struct GenerateInput { pub periode: String }

// ---------- Rekrutmen ----------
#[derive(Serialize)]
pub struct LowonganResponse {
    pub id: i32, pub posisi: String, pub divisi: String, pub penempatan: String, pub status: String, pub jumlah_kandidat: i64,
}
#[derive(Deserialize)]
pub struct LowonganInput { pub posisi: String, pub divisi: String, pub penempatan: Option<String>, pub status: Option<String> }
#[derive(Serialize)]
pub struct KandidatResponse {
    pub id: i32, pub nama: String, pub email: String, pub telepon: String, pub lowongan_id: i32,
    pub posisi: String, pub tahap: String, pub waktu_wawancara: Option<String>,
}
#[derive(Deserialize)]
pub struct KandidatInput {
    pub nama: String, pub email: String, pub telepon: Option<String>, pub lowongan_id: i32,
    pub tahap: Option<String>, pub waktu_wawancara: Option<String>,
}
#[derive(Deserialize)]
pub struct TahapInput { pub tahap: String }

// ---------- Kinerja ----------
#[derive(Serialize)]
pub struct KinerjaResponse {
    pub id: i32, pub karyawan_id: i32, pub karyawan_nama: String, pub divisi: String, pub jabatan: String,
    pub periode: String, pub skor: i32, pub catatan: String,
}
#[derive(Deserialize)]
pub struct KinerjaInput { pub karyawan_id: i32, pub periode: String, pub skor: i32, pub catatan: Option<String> }
#[derive(Serialize)]
pub struct RingkasanTim { pub divisi: String, pub rata_rata: f64, pub jumlah: i64 }

// ---------- Dokumen (migrasi 005) ----------
// Respons metadata dokumen: TANPA nama_simpan / path fisik — itu
// detail penyimpanan internal; unduh hanya lewat GET /dokumen/:id/unduh.
#[derive(Serialize)]
pub struct DokumenResponse {
    pub id: i32, pub pemilik_tipe: String, pub pemilik_id: i32, pub kategori: String,
    pub nama_asli: String, pub mime: String, pub ukuran: i64,
    pub diupload_oleh: String, pub aktif: bool, pub dibuat_pada: String,
}

// ---------- Dashboard ----------
#[derive(Serialize)]
pub struct GrafikItem { pub tanggal: String, pub hari: String, pub hadir: i64, pub terlambat: i64, pub izin: i64, pub dinas: i64 }
#[derive(Serialize)]
pub struct OnboardingItem { pub id: i32, pub nama: String, pub tahap_persen: i32, pub tugas: String }
#[derive(Serialize)]
pub struct JadwalItem { pub id: i32, pub kandidat_nama: String, pub posisi: String, pub waktu: String }
#[derive(Serialize)]
pub struct DashboardResponse {
    pub total_karyawan: i64, pub hadir_hari_ini: i64, pub sedang_cuti: i64, pub lowongan_aktif: i64,
    pub pengajuan_menunggu_jumlah: i64, pub grafik_kehadiran: Vec<GrafikItem>,
    pub onboarding: Vec<OnboardingItem>, pub persetujuan_menunggu: Vec<CutiResponse>,
    pub jadwal_wawancara: Vec<JadwalItem>,
}
