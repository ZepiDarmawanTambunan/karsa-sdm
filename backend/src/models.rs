use serde::{Deserialize, Serialize};

// ---------- Auth ----------
#[derive(Deserialize)]
pub struct LoginRequest { pub email: String, pub password: String }
#[derive(Serialize)]
pub struct UserPublic { pub id: i32, pub nama: String, pub email: String, pub peran: String, pub karyawan_id: Option<i32> }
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
    // Kolom payroll resmi & persetujuan berjenjang (migrasi 008/012).
    // Semua opsional agar klien lama tetap sah: status_ptkp kosong
    // berarti bawaan "TK/0"; ikut_bpjs_* kosong berarti ikut (true);
    // atasan_id null berarti tanpa atasan (pengajuan langsung ke HR).
    pub status_ptkp: Option<String>, pub npwp: Option<String>,
    pub kelas_risiko_jkk: Option<i32>,
    pub ikut_bpjs_kes: Option<bool>, pub ikut_bpjs_tk: Option<bool>,
    pub nama_bank: Option<String>, pub rekening_bank: Option<String>,
    pub atasan_id: Option<i32>,
    // Jenis kelamin & wilayah (migrasi 013): jenis_kelamin "L"/"P";
    // provinsi + kabupaten_kota untuk pencocokan upah minimum.
    pub jenis_kelamin: Option<String>,
    pub provinsi: Option<String>, pub kabupaten_kota: Option<String>,
    // Cabang tempat bekerja (migrasi 018) — opsional.
    pub cabang_id: Option<i32>,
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
    // Snapshot lokasi check-in (migrasi 013).
    pub lokasi_lat: Option<f64>, pub lokasi_long: Option<f64>,
    pub jarak_meter: Option<f64>, pub penanda_lokasi: Option<String>,
    // URL relatif foto absensi online (migrasi 023) — path fisik
    // TIDAK PERNAH keluar; klien mengambil berkas lewat URL ini
    // dengan token (GET /absensi/:id/foto/masuk|keluar).
    pub foto_masuk_url: Option<String>, pub foto_keluar_url: Option<String>,
}
/// Body check-in: karyawan + koordinat perangkat OPSIONAL. Tanpa
/// koordinat (izin ditolak / geolocation tak tersedia) check-in
/// tetap dicatat dengan penanda TANPA_LOKASI.
#[derive(Deserialize)]
pub struct CheckinInput {
    pub karyawan_id: i32,
    pub lat: Option<f64>, pub long: Option<f64>,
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

// ---------- Rekap Absensi Periode (migrasi 024) ----------
/// Satu tanggal keterlambatan beserta menit telatnya.
#[derive(Serialize, Clone)]
pub struct TerlambatRincian { pub tanggal: String, pub menit: i64 }
/// Rekap kehadiran satu karyawan dalam satu rentang tanggal:
/// hitungan per status + total menit terlambat (dari jam masuk
/// aktual vs jam mulai snapshot jadwal + toleransi snapshot;
/// baris lama tanpa snapshot toleransi dihitung toleransi 0).
#[derive(Serialize)]
pub struct RekapPeriodeItem {
    pub karyawan_id: i32, pub nama: String, pub divisi: String,
    pub jumlah_hadir: i64, pub jumlah_terlambat: i64,
    pub total_menit_terlambat: i64,
    pub terlambat_rincian: Vec<TerlambatRincian>,
    pub jumlah_alpa: i64, pub tanggal_alpa: Vec<String>,
    pub jumlah_izin: i64, pub jumlah_dinas: i64,
    pub jumlah_hari_tercatat: i64,
}

// ---------- Cuti ----------
#[derive(Serialize)]
pub struct CutiResponse {
    pub id: i32, pub karyawan_id: i32, pub karyawan_nama: String, pub divisi: String, pub jenis: String,
    pub tanggal_mulai: String, pub tanggal_selesai: String, pub alasan: String, pub status: String,
    // Label ramah status berjenjang ("Menunggu Atasan", "Menunggu HR",
    // "Disetujui", ...) + tautan master jenis cuti & jumlah hari kerja
    // terhitung (migrasi 010/012).
    pub status_label: String, pub jenis_cuti_id: Option<i32>, pub jumlah_hari: Option<f64>,
}
#[derive(Deserialize)]
pub struct CutiInput {
    pub karyawan_id: i32, pub jenis: String, pub tanggal_mulai: String, pub tanggal_selesai: String,
    pub alasan: Option<String>,
    // Master jenis cuti (migrasi 010): bila diisi, nama jenis diambil
    // dari master (kolom jenis tetap disimpan sebagai teks snapshot).
    pub jenis_cuti_id: Option<i32>,
}
#[derive(Deserialize)]
pub struct StatusInput { pub status: String }
/// Aksi persetujuan pengajuan (cuti/lembur/perjalanan): status yang
/// diminta klien adalah AKSI ("Disetujui"/"Ditolak"/"Dibatalkan");
/// status tersimpan dihitung alur berjenjang di Service. jam_realisasi
/// khusus lembur: jam aktual yang dikonfirmasi penyetuju final.
#[derive(Deserialize)]
pub struct PengajuanStatusInput { pub status: String, pub jam_realisasi: Option<f64> }

// ---------- Perjalanan Dinas (migrasi 006) ----------
// total_biaya tidak diterima dari klien: dihitung server dari tiga
// komponen biaya dan jumlah hari inklusif (service perjalanan).
#[derive(Serialize)]
pub struct PerjalananResponse {
    pub id: i32, pub karyawan_id: i32, pub karyawan_nama: String, pub divisi: String, pub jabatan: String,
    pub tujuan: String, pub keperluan: String, pub tanggal_berangkat: String, pub tanggal_kembali: String,
    pub jumlah_hari: i64, pub biaya_transport: i64, pub biaya_penginapan: i64, pub uang_harian: i64,
    pub total_biaya: i64, pub status: String, pub status_label: String, pub dibuat_pada: String,
}
#[derive(Deserialize)]
pub struct PerjalananInput {
    pub karyawan_id: i32, pub tujuan: String, pub keperluan: String,
    pub tanggal_berangkat: String, pub tanggal_kembali: String,
    pub biaya_transport: i64, pub biaya_penginapan: i64, pub uang_harian: i64,
}

// ---------- Payroll ----------
#[derive(Serialize)]
pub struct PayrollDetailItem {
    pub id: i32, pub nama: String, pub jenis: String, pub jumlah: i64,
    pub urutan: i32, pub keterangan: Option<String>,
}
#[derive(Serialize)]
pub struct PayrollResponse {
    pub id: i32, pub karyawan_id: i32, pub karyawan_nama: String, pub divisi: String, pub jabatan: String, pub periode: String,
    pub gaji_pokok: i64, pub tunjangan: i64, pub bpjs_kesehatan: i64, pub bpjs_ketenagakerjaan: i64,
    pub pph21: i64, pub gaji_bersih: i64, pub status: String,
    // Kolom payroll resmi (migrasi 008) + rincian baris untuk slip.
    pub bruto_pajak: i64, pub total_beban_perusahaan: i64,
    pub status_ptkp: Option<String>, pub kategori_ter: Option<String>, pub tarif_ter: Option<f64>,
    pub bulan_terakhir: bool, pub versi_parameter: Option<String>,
    pub detail: Vec<PayrollDetailItem>,
}
#[derive(Deserialize)]
pub struct GenerateInput {
    pub periode: String,
    // Paksa perhitungan bulan terakhir (rekonsiliasi tahunan Pasal 17)
    // untuk generate ini — bawaan: hanya periode Desember.
    pub paksa_bulan_terakhir: Option<bool>,
}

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
    // Widget pengingat kontrak (migrasi 011): kontrak Berjalan yang
    // berakhir dalam 30 hari ke depan (termasuk yang sudah lewat).
    pub kontrak_segera_berakhir: Vec<KontrakResponse>,
    // Widget SP aktif (migrasi 015): surat peringatan yang masih
    // berlaku hari ini.
    pub sp_aktif: Vec<SpResponse>,
    // Peringatan upah minimum (migrasi 014): karyawan Aktif yang
    // gaji pokoknya di bawah upah minimum wilayah & tahun berjalan.
    pub karyawan_di_bawah_umk: Vec<PeringatanUmkItem>,
    // Antrean klaim menunggu (migrasi 016) ikut dihitung dalam
    // pengajuan_menunggu_jumlah; rincian klaim ada di halaman Klaim.
    pub klaim_menunggu_jumlah: i64,
    // Hitungan karyawan per cabang (migrasi 018) — ringkasan
    // tampilan saja, BUKAN isolasi data.
    pub per_cabang: Vec<CabangRingkasan>,
    // Sertifikat mendekati kedaluwarsa (<= 60 hari, migrasi 021).
    pub sertifikat_mendekati: Vec<PelatihanResponse>,
}

// ---------- Parameter Sistem (migrasi 007) ----------
#[derive(Serialize)]
pub struct ParameterResponse {
    pub id: i32, pub kunci: String, pub nilai: String, pub satuan: String,
    pub kelompok: String, pub label: String, pub jenis: String,
    pub nilai_regulasi: Option<String>, pub sumber_regulasi: Option<String>,
    pub min_sah: Option<f64>, pub maks_sah: Option<f64>,
    pub berlaku_mulai: String, pub alasan: Option<String>,
    pub diubah_oleh_nama: Option<String>, pub dibuat_pada: String,
    /// True bila jenis REGULASI dan nilai efektif != nilai regulasi.
    pub menyimpang_regulasi: bool,
}
#[derive(Deserialize)]
pub struct ParameterUpdateInput {
    pub nilai: String,
    // Bawaan: hari ini. Boleh tanggal lampau (berlaku surut) — dicatat
    // apa adanya; perhitungan memakai versi yang berlaku pada periode.
    pub berlaku_mulai: Option<String>,
    pub alasan: String,
}
#[derive(Serialize)]
pub struct ReferensiPajakResponse {
    pub ptkp: Vec<crate::entities::ref_ptkp::Model>,
    pub pasal17: Vec<crate::entities::ref_tarif_pasal17::Model>,
    pub ter: Vec<crate::entities::ref_tarif_ter::Model>,
}

// ---------- Komponen Gaji (migrasi 008) ----------
pub type KomponenGajiResponse = crate::entities::komponen_gaji::Model;
#[derive(Deserialize)]
pub struct KomponenGajiInput {
    pub nama: String, pub jenis: String, pub basis: String,
    pub nilai_persen: Option<f64>, pub nilai_nominal: Option<i64>,
    pub kena_pajak: Option<bool>, pub masuk_dasar_bpjs: Option<bool>, pub tetap: Option<bool>,
    // Hanya dipakai PUT (edit definisi): status aktif komponen.
    // Pada POST (buat baru) diabaikan — komponen baru selalu aktif.
    pub aktif: Option<bool>,
}
#[derive(Serialize)]
pub struct PenugasanKomponenResponse {
    pub id: i32, pub karyawan_id: i32, pub komponen_id: i32, pub komponen_nama: String,
    pub jenis: String, pub basis: String,
    pub nilai_persen: Option<f64>, pub nilai_nominal: Option<i64>,
    pub nilai_persen_override: Option<f64>, pub nilai_nominal_override: Option<i64>,
    pub kena_pajak: bool, pub masuk_dasar_bpjs: bool, pub tetap: bool, pub aktif: bool,
}
#[derive(Deserialize)]
pub struct PenugasanKomponenInput {
    pub komponen_id: i32,
    pub nilai_persen_override: Option<f64>, pub nilai_nominal_override: Option<i64>,
}

// ---------- Lembur (migrasi 009) ----------
#[derive(Serialize)]
pub struct LemburSegmenItem { pub pengali: f64, pub jam: f64, pub jumlah: i64 }
#[derive(Serialize)]
pub struct LemburResponse {
    pub id: i32, pub karyawan_id: i32, pub karyawan_nama: String, pub divisi: String,
    pub tanggal: String, pub jam_mulai: String, pub jam_selesai: String,
    pub jenis: String, pub alasan: String, pub status: String, pub status_label: String,
    pub total_jam: f64, pub upah_sejam: i64, pub dasar_upah: i64, pub total_upah: i64,
    pub pola: Option<String>, pub masuk_payroll: bool, pub payroll_id: Option<i32>,
    pub segmen: Vec<LemburSegmenItem>, pub dibuat_pada: String,
    /// Peringatan batas lembur (parameter maks per hari/minggu) —
    /// dihitung saat dibaca untuk baris yang masih menunggu.
    pub peringatan: Option<String>,
    // Aturan lembur (migrasi 024): perintah tertaut, jam realisasi,
    // dan rincian durasi menit (rencana/realisasi/dibayar).
    pub perintah_id: Option<i32>,
    pub realisasi_mulai: Option<String>, pub realisasi_selesai: Option<String>,
    pub durasi_rencana_menit: Option<i32>, pub durasi_realisasi_menit: Option<i32>,
    pub durasi_dibayar_menit: Option<i32>,
}
#[derive(Deserialize)]
pub struct LemburInput {
    pub karyawan_id: i32, pub tanggal: String, pub jam_mulai: String, pub jam_selesai: String,
    pub jenis: String, pub alasan: Option<String>,
    // Aturan lembur (migrasi 024): perintah (SPL) tertaut — wajib
    // di mode PERINTAH, opsional di HIBRIDA, diabaikan di PENGAJUAN.
    pub perintah_id: Option<i32>,
    // Realisasi boleh diisi sejak pengajuan susulan dibuat.
    pub realisasi_mulai: Option<String>, pub realisasi_selesai: Option<String>,
}

/// Isi/ubah jam realisasi lembur (PUT /lembur/:id/realisasi).
#[derive(Deserialize)]
pub struct RealisasiInput {
    pub realisasi_mulai: String, pub realisasi_selesai: String,
}

// ---------- Perintah Lembur / SPL (migrasi 024) ----------
#[derive(Serialize)]
pub struct PerintahLemburResponse {
    pub id: i32, pub karyawan_id: i32, pub karyawan_nama: String, pub divisi: String,
    pub tanggal: String, pub jam_mulai_rencana: String, pub jam_selesai_rencana: String,
    pub tugas: String, pub dibuat_oleh_id: Option<i32>, pub dibuat_oleh_nama: Option<String>,
    pub status: String, pub dibuat_pada: String,
}
#[derive(Deserialize)]
pub struct PerintahLemburInput {
    pub karyawan_id: i32, pub tanggal: String,
    pub jam_mulai: String, pub jam_selesai: String, pub tugas: Option<String>,
}

// ---------- Kalender & Jenis Cuti (migrasi 010) ----------
pub type HariLiburResponse = crate::entities::hari_libur::Model;
#[derive(Deserialize)]
pub struct HariLiburInput {
    pub tanggal: String, pub nama: String, pub jenis: String, pub sumber: Option<String>,
    /// Migrasi 024: tetapkan hari libur ini BUKAN hari lembur
    /// (false). Kosong pada ubah = pertahankan nilai lama; pada
    /// buat baru kosong berarti true (berlaku).
    pub lembur_berlaku: Option<bool>,
}
/// Penetapan flag lembur hari libur (PUT /kalender/libur/:id/lembur-berlaku).
#[derive(Deserialize)]
pub struct LemburBerlakuInput { pub lembur_berlaku: bool }
pub type JenisCutiResponse = crate::entities::jenis_cuti::Model;
#[derive(Serialize)]
pub struct SaldoCutiResponse {
    pub id: i32, pub karyawan_id: i32, pub jenis_cuti_id: i32,
    pub jenis_kode: String, pub jenis_nama: String, pub tahun: i32,
    pub kuota_awal: f64, pub dibawa: f64, pub terpakai: f64, pub sisa: f64,
}

// ---------- Kontrak Kerja (migrasi 011) ----------
#[derive(Serialize)]
pub struct KontrakResponse {
    pub id: i32, pub karyawan_id: i32, pub karyawan_nama: String, pub divisi: String,
    pub jabatan: String, pub jenis: String, pub nomor_kontrak: String,
    pub tanggal_mulai: String, pub tanggal_selesai: Option<String>,
    pub masa_percobaan_bulan: Option<i32>, pub gaji_pokok: i64,
    pub status: String, pub kontrak_sebelumnya_id: Option<i32>,
    pub kompensasi: Option<i64>, pub estimasi_kompensasi: i64,
    pub sisa_hari: Option<i64>, pub catatan: Option<String>, pub dibuat_pada: String,
}
#[derive(Deserialize)]
pub struct KontrakInput {
    pub karyawan_id: i32, pub jenis: String, pub nomor_kontrak: String,
    pub tanggal_mulai: String, pub tanggal_selesai: Option<String>,
    pub masa_percobaan_bulan: Option<i32>, pub catatan: Option<String>,
}
#[derive(Deserialize)]
pub struct KontrakPerpanjangInput {
    // Tanggal selesai kontrak BARU (wajib untuk PKWT). Kontrak baru
    // mulai sehari setelah kontrak lama selesai.
    pub tanggal_selesai_baru: String,
    // Nomor kontrak baru; bawaan: nomor lama + "-P".
    pub nomor_kontrak_baru: Option<String>,
    pub catatan: Option<String>,
}

// ---------- Upah Minimum (migrasi 014) ----------
pub type UpahMinimumResponse = crate::entities::upah_minimum::Model;
#[derive(Deserialize)]
pub struct UpahMinimumInput {
    pub provinsi: String, pub kabupaten_kota: Option<String>,
    pub tahun: i32, pub nilai: i64,
}
/// Satu karyawan yang gaji pokoknya di bawah upah minimum yang
/// berlaku untuk wilayah & tahunnya.
#[derive(Serialize)]
pub struct PeringatanUmkItem {
    pub karyawan_id: i32, pub karyawan_nama: String, pub divisi: String,
    pub gaji_pokok: i64, pub provinsi: String, pub kabupaten_kota: Option<String>,
    pub upah_minimum: i64, pub wilayah_label: String, pub tahun: i32,
}

// ---------- Riwayat Karier & Surat Peringatan (migrasi 015) ----------
#[derive(Deserialize)]
pub struct KarierInput {
    pub tanggal_efektif: String, pub jenis: String,
    pub dari: Option<String>, pub ke: Option<String>, pub keterangan: Option<String>,
}
#[derive(Serialize)]
pub struct KarierResponse {
    pub id: i32, pub karyawan_id: i32, pub karyawan_nama: String,
    pub tanggal_efektif: String, pub jenis: String,
    pub dari: Option<String>, pub ke: Option<String>, pub keterangan: Option<String>,
    pub dibuat_pada: String,
}
#[derive(Deserialize)]
pub struct SpInput {
    pub tingkat: String, pub tanggal: String, pub alasan: String, pub berlaku_sampai: String,
}
#[derive(Serialize)]
pub struct SpResponse {
    pub id: i32, pub karyawan_id: i32, pub karyawan_nama: String,
    pub tingkat: String, pub tanggal: String, pub alasan: String,
    pub berlaku_sampai: String, pub status: String,
    /// Status tampil terhitung: BERLAKU (masih dalam masa berlaku),
    /// BERAKHIR (lewat masa berlaku), DICABUT, atau DIARSIPKAN.
    pub status_tampil: String, pub dibuat_pada: String,
}
#[derive(Deserialize)]
pub struct SpStatusInput { pub status: String }

// ---------- Klaim & Kasbon (migrasi 016) ----------
pub type KategoriKlaimResponse = crate::entities::kategori_klaim::Model;
#[derive(Deserialize)]
pub struct KategoriKlaimInput { pub nama: String }
#[derive(Deserialize)]
pub struct KlaimInput {
    pub karyawan_id: i32, pub kategori_id: i32, pub tanggal: String,
    pub nominal: i64, pub keterangan: Option<String>,
}
#[derive(Serialize)]
pub struct KlaimResponse {
    pub id: i32, pub karyawan_id: i32, pub karyawan_nama: String, pub divisi: String,
    pub kategori_id: Option<i32>, pub kategori: String, pub tanggal: String,
    pub nominal: i64, pub keterangan: Option<String>, pub status: String,
    pub status_label: String, pub masuk_payroll: bool, pub payroll_id: Option<i32>,
    pub dibuat_pada: String,
}
#[derive(Deserialize)]
pub struct KasbonInput {
    pub karyawan_id: i32, pub tanggal: String, pub nominal: i64,
    pub cicilan_per_bulan: i64, pub keterangan: Option<String>,
}
#[derive(Deserialize)]
pub struct KasbonUpdateInput {
    pub cicilan_per_bulan: i64, pub keterangan: Option<String>,
}
#[derive(Serialize)]
pub struct KasbonResponse {
    pub id: i32, pub karyawan_id: i32, pub karyawan_nama: String, pub divisi: String,
    pub tanggal: String, pub nominal: i64, pub cicilan_per_bulan: i64,
    pub total_terbayar: i64, pub sisa: i64, pub status: String,
    pub keterangan: Option<String>, pub dibuat_pada: String,
}

// ---------- Audit Log (migrasi 017) ----------
pub type AuditResponse = crate::entities::audit_log::Model;

// ---------- Rekap PPh Tahunan (gaya 1721-A1, rekap internal) ----------
#[derive(Serialize)]
pub struct RekapPajakItem {
    pub karyawan_id: i32, pub karyawan_nama: String, pub status_ptkp: Option<String>,
    pub jumlah_bulan: i64, pub total_bruto: i64,
    pub biaya_jabatan: i64, pub iuran_karyawan: i64, pub total_pengurang: i64,
    pub pph_terutang: i64, pub pph_dibayar: i64, pub selisih: i64,
    /// REKONSILIASI_DESEMBER bila tahun itu punya baris bulan
    /// terakhir resmi; selain itu JUMLAH_BULANAN.
    pub sumber_pph: String,
}

// ---------- Impor Karyawan CSV ----------
#[derive(Serialize)]
pub struct ImporBarisHasil {
    pub baris: usize, pub berhasil: bool, pub pesan: String,
}
#[derive(Serialize)]
pub struct ImporHasil {
    pub total: usize, pub berhasil: usize, pub gagal: usize,
    pub rincian: Vec<ImporBarisHasil>,
}

// ---------- Cabang (migrasi 018) ----------
#[derive(Deserialize)]
pub struct CabangInput {
    pub nama: String, pub kota: String, pub alamat: Option<String>,
}
pub type CabangResponse = crate::entities::cabang::Model;
#[derive(Serialize)]
pub struct CabangRingkasan {
    pub cabang_id: Option<i32>, pub nama: String, pub jumlah: i64,
}

// ---------- THR (migrasi 019) ----------
#[derive(Deserialize)]
pub struct JadwalThrInput {
    pub tahun: i32, pub tanggal_bayar: String, pub keterangan: Option<String>,
}
#[derive(Serialize)]
pub struct JadwalThrResponse {
    pub id: i32, pub tahun: i32, pub tanggal_bayar: String,
    pub keterangan: Option<String>, pub status: String,
    pub jumlah_penerima: i64, pub total_nominal: i64,
    pub dibuat_pada: String, pub diubah_pada: String, pub dibayar_pada: Option<String>,
}
pub type ThrPenerimaResponse = crate::entities::thr_penerima::Model;
#[derive(Deserialize)]
pub struct StatusJadwalInput { pub status: String }

// ---------- Pesangon (migrasi 020) ----------
#[derive(Deserialize)]
pub struct PesangonHitungInput {
    pub karyawan_id: i32, pub tanggal_phk: String, pub alasan_kode: String,
    pub penggantian_hak: Option<i64>, pub keterangan: Option<String>,
}
#[derive(Serialize)]
pub struct PesangonHitungResponse {
    pub karyawan_id: i32, pub karyawan_nama: String, pub tanggal_phk: String,
    pub alasan_kode: String, pub alasan_nama: String,
    pub pengali_pesangon: f64, pub pengali_upmk: f64,
    pub masa_kerja_bulan: i32, pub upah_sebulan: i64,
    pub bulan_pesangon: i32, pub nominal_pesangon: i64,
    pub bulan_upmk: i32, pub nominal_upmk: i64,
    pub penggantian_hak: i64, pub total: i64,
}
pub type PesangonResponse = crate::entities::pesangon::Model;
#[derive(Serialize)]
pub struct ReferensiPesangonResponse {
    pub band_pesangon: Vec<crate::entities::ref_pesangon_band::Model>,
    pub band_upmk: Vec<crate::entities::ref_upmk_band::Model>,
    pub alasan: Vec<crate::entities::alasan_phk::Model>,
}

// ---------- Pelatihan (migrasi 021) ----------
#[derive(Deserialize)]
pub struct PelatihanInput {
    pub karyawan_id: i32, pub nama_pelatihan: String, pub penyelenggara: String,
    pub tanggal_mulai: String, pub tanggal_selesai: String,
    pub nomor_sertifikat: Option<String>, pub berlaku_sampai: Option<String>,
    pub keterangan: Option<String>,
}
#[derive(Serialize)]
pub struct PelatihanResponse {
    pub id: i32, pub karyawan_id: i32, pub karyawan_nama: String, pub divisi: String,
    pub nama_pelatihan: String, pub penyelenggara: String,
    pub tanggal_mulai: String, pub tanggal_selesai: String,
    pub nomor_sertifikat: Option<String>, pub berlaku_sampai: Option<String>,
    pub status_sertifikat: String,
    pub keterangan: Option<String>, pub dibuat_pada: String, pub diubah_pada: String,
}

// ---------- Permintaan PDP (migrasi 022) ----------
#[derive(Deserialize)]
pub struct PdpInput {
    pub karyawan_id: Option<i32>, pub subjek_nama: String, pub jenis: String,
    pub tanggal: String, pub keterangan: Option<String>,
}
#[derive(Deserialize)]
pub struct PdpStatusInput { pub status: String }
pub type PdpResponse = crate::entities::permintaan_pdp::Model;
