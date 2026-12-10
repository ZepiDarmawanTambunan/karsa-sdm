import { useAuth } from "@/store/auth";

export const API_URL =
  process.env.NEXT_PUBLIC_API_URL || "http://localhost:8080/api";

export class ApiError extends Error {
  offline = false;
}

async function request<T>(path: string, options: RequestInit = {}): Promise<T> {
  const token = useAuth.getState().token;
  let res: Response;
  try {
    res = await fetch(`${API_URL}${path}`, {
      ...options,
      headers: {
        "Content-Type": "application/json",
        ...(token ? { Authorization: `Bearer ${token}` } : {}),
        ...(options.headers || {}),
      },
    });
  } catch {
    const e = new ApiError("Tidak dapat terhubung ke server");
    e.offline = true;
    throw e;
  }
  if (!res.ok) {
    // Format error tunggal API: { error: { code, message } }.
    let msg = `Terjadi kesalahan (${res.status})`;
    try {
      const body = await res.json();
      if (typeof body?.error === "string") msg = body.error;
      else if (body?.error?.message) msg = body.error.message;
      else if (body?.message) msg = body.message;
    } catch { /* abaikan */ }
    if (res.status === 401) {
      if (path.startsWith("/auth/login")) {
        // Pesan khusus akun nonaktif dari server dipertahankan;
        // selain itu pesan login dibuat generik.
        if (!msg.includes("dinonaktifkan")) msg = "Email atau kata sandi salah.";
      } else {
        // Sesi tidak valid/kedaluwarsa -> bersihkan sesi & kembali ke login.
        msg = "Sesi berakhir. Silakan login kembali.";
        useAuth.getState().logout();
        if (typeof window !== "undefined" && window.location.pathname !== "/login") {
          window.location.href = "/login";
        }
      }
    }
    throw new ApiError(msg);
  }
  if (res.status === 204) return undefined as T;
  const text = await res.text();
  if (!text) return undefined as T;
  try { return JSON.parse(text) as T; } catch { return text as T; }
}

/** Baca pesan error dari body {error:{code,message}} — dipakai apa adanya. */
async function pesanErrorDariBody(res: Response): Promise<string> {
  let msg = `Terjadi kesalahan (${res.status})`;
  try {
    const body = await res.json();
    if (typeof body?.error === "string") msg = body.error;
    else if (body?.error?.message) msg = body.error.message;
    else if (body?.message) msg = body.message;
  } catch { /* body bukan JSON: pakai pesan bawaan berbasis status */ }
  return msg;
}

/** Samakan penanganan 401 dengan request(): sesi mati -> logout + ke /login. */
function tangani401(msg: string): string {
  useAuth.getState().logout();
  if (typeof window !== "undefined" && window.location.pathname !== "/login") {
    window.location.href = "/login";
  }
  return "Sesi berakhir. Silakan login kembali.";
}

/**
 * Unggah berkas multipart/form-data. Header Authorization saja —
 * Content-Type (termasuk boundary) dibiarkan diisi browser/fetch sendiri.
 * Error dinormalisasi sama seperti request() termasuk 401 -> logout,
 * dan pesan server (mis. 413/415) ditampilkan apa adanya.
 */
async function upload<T>(path: string, formData: FormData): Promise<T> {
  const token = useAuth.getState().token;
  let res: Response;
  try {
    res = await fetch(`${API_URL}${path}`, {
      method: "POST",
      body: formData,
      headers: token ? { Authorization: `Bearer ${token}` } : {},
    });
  } catch {
    const e = new ApiError("Tidak dapat terhubung ke server");
    e.offline = true;
    throw e;
  }
  if (!res.ok) {
    let msg = await pesanErrorDariBody(res);
    if (res.status === 401) msg = tangani401(msg);
    throw new ApiError(msg);
  }
  if (res.status === 204) return undefined as T;
  const text = await res.text();
  if (!text) return undefined as T;
  try { return JSON.parse(text) as T; } catch { return text as T; }
}

/**
 * Unduh berkas biner dengan header Authorization: blob -> object URL ->
 * klik <a download>. Pesan error dari body error.message dipakai apa adanya.
 */
async function unduh(path: string, namaFallback: string): Promise<void> {
  const token = useAuth.getState().token;
  let res: Response;
  try {
    res = await fetch(`${API_URL}${path}`, {
      headers: token ? { Authorization: `Bearer ${token}` } : {},
    });
  } catch {
    const e = new ApiError("Tidak dapat terhubung ke server");
    e.offline = true;
    throw e;
  }
  if (!res.ok) {
    let msg = await pesanErrorDariBody(res);
    if (!msg || msg.startsWith("Terjadi kesalahan")) msg = `Gagal mengunduh (${res.status})`;
    if (res.status === 401) msg = tangani401(msg);
    throw new ApiError(msg);
  }
  const blob = await res.blob();
  const url = URL.createObjectURL(blob);
  const a = document.createElement("a");
  a.href = url; a.download = namaFallback; a.click();
  URL.revokeObjectURL(url);
}

/**
 * Ambil berkas biner (mis. foto absensi) dengan header Authorization
 * dan kembalikan object URL untuk ditampilkan di <img>. Pemanggil
 * bertanggung jawab memanggil URL.revokeObjectURL setelah selesai.
 */
async function blobUrl(path: string): Promise<string> {
  const token = useAuth.getState().token;
  let res: Response;
  try {
    res = await fetch(`${API_URL}${path}`, {
      headers: token ? { Authorization: `Bearer ${token}` } : {},
    });
  } catch {
    const e = new ApiError("Tidak dapat terhubung ke server");
    e.offline = true;
    throw e;
  }
  if (!res.ok) {
    let msg = await pesanErrorDariBody(res);
    if (res.status === 401) msg = tangani401(msg);
    throw new ApiError(msg);
  }
  const blob = await res.blob();
  return URL.createObjectURL(blob);
}

export const api = {
  get: <T>(p: string) => request<T>(p),
  post: <T>(p: string, body?: unknown) =>
    request<T>(p, { method: "POST", body: body ? JSON.stringify(body) : undefined }),
  put: <T>(p: string, body?: unknown) =>
    request<T>(p, { method: "PUT", body: body ? JSON.stringify(body) : undefined }),
  requestDelete: <T>(p: string) => request<T>(p, { method: "DELETE" }),
  upload,
  unduh,
  blobUrl,
};

/** Unduh file dengan header Authorization (untuk ekspor CSV). */
export async function downloadWithAuth(path: string, filename: string) {
  const token = useAuth.getState().token;
  let res: Response;
  try {
    res = await fetch(`${API_URL}${path}`, {
      headers: token ? { Authorization: `Bearer ${token}` } : {},
    });
  } catch {
    throw new ApiError("Tidak dapat terhubung ke server");
  }
  if (!res.ok) throw new ApiError(`Gagal mengunduh (${res.status})`);
  const blob = await res.blob();
  const url = URL.createObjectURL(blob);
  const a = document.createElement("a");
  a.href = url; a.download = filename; a.click();
  URL.revokeObjectURL(url);
}

export function rupiah(n: number | undefined | null): string {
  return "Rp" + Number(n || 0).toLocaleString("id-ID");
}
export function errMsg(e: unknown): string {
  return e instanceof Error ? e.message : "Terjadi kesalahan tak terduga";
}
export function isOffline(e: unknown): boolean {
  return e instanceof ApiError && e.offline;
}

/* ---------------- Tipe data sesuai kontrak API ---------------- */
export interface DashboardData {
  total_karyawan: number; hadir_hari_ini: number; sedang_cuti: number;
  lowongan_aktif: number; pengajuan_menunggu_jumlah: number;
  grafik_kehadiran: { tanggal: string; hari: string; hadir: number; terlambat: number; izin: number; dinas: number }[];
  onboarding: { id: number; nama: string; tahap_persen: number; tugas: string }[];
  persetujuan_menunggu: PengajuanCuti[];
  jadwal_wawancara: { id: number; kandidat_nama: string; posisi: string; waktu: string }[];
  kontrak_segera_berakhir?: Kontrak[];
  sp_aktif?: SuratPeringatan[];
  karyawan_di_bawah_umk?: PeringatanUmk[];
  klaim_menunggu_jumlah?: number;
  per_cabang?: CabangRingkasan[];
  sertifikat_mendekati?: Pelatihan[];
}
export interface Karyawan {
  id: number; nama: string; email: string; telepon: string; divisi: string;
  jabatan: string; status: string; tanggal_masuk: string; gaji_pokok: number;
  status_ptkp?: string; npwp?: string | null; kelas_risiko_jkk?: number | null;
  ikut_bpjs_kes?: boolean; ikut_bpjs_tk?: boolean;
  nama_bank?: string | null; rekening_bank?: string | null;
  atasan_id?: number | null; atasan_nama?: string | null;
  jenis_kelamin?: string | null; provinsi?: string | null; kabupaten_kota?: string | null;
  cabang_id?: number | null;
}
export interface Absensi {
  id: number; karyawan_id: number; karyawan_nama: string; divisi: string; tanggal: string;
  jam_masuk: string; jam_keluar: string; status: string; lembur_jam: number;
  jadwal_nama?: string | null; jadwal_masuk?: string | null; jadwal_keluar?: string | null;
  keterangan?: string | null;
  lokasi_lat?: number | null; lokasi_long?: number | null;
  jarak_meter?: number | null; penanda_lokasi?: string | null;
  foto_masuk_url?: string | null; foto_keluar_url?: string | null;
}
export interface Pengguna {
  id: number; nama: string; email: string; peran: string;
  karyawan_id: number | null; karyawan_nama: string | null; aktif: boolean;
}
export interface JamKerja {
  id: number; nama: string; tipe: string; jam_masuk: string; jam_keluar: string;
  lintas_hari: boolean; toleransi_menit: number; hari_kerja: string | null; aktif: boolean;
}
export interface Roster {
  id: number; karyawan_id: number; karyawan_nama: string; tanggal: string;
  jam_kerja_id: number; jam_kerja_nama: string;
}
export interface PengajuanCuti {
  id: number; karyawan_id?: number; karyawan_nama?: string; divisi?: string; jenis: string;
  tanggal_mulai: string; tanggal_selesai: string; alasan: string; status: string;
  status_label?: string; jenis_cuti_id?: number | null; jumlah_hari?: number | null;
}
export interface PayrollDetail {
  id: number; nama: string; jenis: string; jumlah: number; urutan: number; keterangan?: string | null;
}
export interface Payroll {
  id: number; karyawan_id?: number; karyawan_nama: string; divisi: string; jabatan?: string; periode: string;
  gaji_pokok: number; tunjangan: number; bpjs_kesehatan: number;
  bpjs_ketenagakerjaan: number; pph21: number; gaji_bersih: number; status: string;
  bruto_pajak?: number; total_beban_perusahaan?: number;
  status_ptkp?: string | null; kategori_ter?: string | null; tarif_ter?: number | null;
  bulan_terakhir?: boolean; versi_parameter?: string | null;
  detail?: PayrollDetail[];
}
export interface Lowongan { id: number; posisi?: string; judul?: string; divisi?: string; penempatan?: string; status?: string; jumlah_pelamar?: number; jumlah_kandidat?: number }
export interface Kandidat {
  id: number; nama: string; email?: string; telepon?: string; posisi?: string;
  lowongan_id?: number; tahap: string;
}
export type PemilikDokumen = "KARYAWAN" | "KANDIDAT" | "CUTI" | "DINAS" | "KLAIM" | "PELATIHAN";
export interface Dokumen {
  id: number; pemilik_tipe: PemilikDokumen; pemilik_id: number; kategori: string;
  nama_asli: string; mime: string; ukuran: number; diupload_oleh: string;
  aktif: boolean; dibuat_pada: string;
}
/** Alias sesuai nama kontrak backend. */
export type DokumenResponse = Dokumen;
export const KATEGORI_KARYAWAN = ["KTP", "KK", "NPWP", "Ijazah", "Transkrip Nilai", "Foto", "CV", "Kontrak Kerja", "Paklaring", "Sertifikat", "Lainnya"];
export const KATEGORI_KANDIDAT = ["CV", "Lainnya"];
export const KATEGORI_CUTI = ["Surat Dokter", "Bukti Lainnya"];
export const KATEGORI_DINAS = ["Surat Tugas", "Bukti Transport", "Bukti Penginapan", "Lainnya"];
export const KATEGORI_KLAIM = ["Bukti Klaim", "Lainnya"];
export const KATEGORI_PELATIHAN = ["Sertifikat", "Lainnya"];
/** Segmen path daftar dokumen per tipe pemilik (DINAS -> /perjalanan). */
const SEGMEN_DOKUMEN: Record<PemilikDokumen, string> = {
  KARYAWAN: "karyawan", KANDIDAT: "kandidat", CUTI: "cuti", DINAS: "perjalanan", KLAIM: "klaim", PELATIHAN: "pelatihan",
};
export function pathDokumen(pemilikTipe: PemilikDokumen, pemilikId: number): string {
  return `/${SEGMEN_DOKUMEN[pemilikTipe]}/${pemilikId}/dokumen`;
}
export interface Perjalanan {
  id: number; karyawan_id: number; karyawan_nama?: string; divisi?: string; jabatan?: string;
  tujuan: string; keperluan: string; tanggal_berangkat: string; tanggal_kembali: string;
  jumlah_hari: number; biaya_transport: number; biaya_penginapan: number; uang_harian: number;
  total_biaya: number; status: string; status_label?: string; dibuat_pada: string;
}
/** Alias sesuai nama kontrak tugas/backend. */
export type PerjalananDinas = Perjalanan;
export interface ParameterItem {
  id: number; kunci: string; nilai: string; satuan: string; kelompok: string; label: string; jenis: string;
  nilai_regulasi?: string | null; sumber_regulasi?: string | null;
  min_sah?: number | null; maks_sah?: number | null;
  berlaku_mulai: string; alasan?: string | null; diubah_oleh_nama?: string | null; dibuat_pada: string;
  menyimpang_regulasi: boolean;
}
export interface ReferensiPajak {
  ptkp: { status_ptkp: string; nilai?: number; nilai_tahunan?: number; kategori_ter: string }[];
  pasal17: { batas_bawah: number; batas_atas?: number | null; tarif_persen: number }[];
  ter: { kategori: string; batas_bawah: number; batas_atas?: number | null; tarif_persen: number }[];
}
export interface KomponenGaji {
  id: number; nama: string; jenis: string; basis: string;
  nilai_persen?: number | null; nilai_nominal?: number | null;
  kena_pajak: boolean; masuk_dasar_bpjs: boolean; tetap: boolean; aktif: boolean;
}
export interface PenugasanKomponen {
  id: number; karyawan_id: number; komponen_id: number; komponen_nama: string; jenis: string; basis?: string;
  nilai_persen?: number | null; nilai_nominal?: number | null;
  nilai_persen_override?: number | null; nilai_nominal_override?: number | null;
  kena_pajak: boolean; masuk_dasar_bpjs: boolean; tetap: boolean; aktif: boolean;
}
export interface LemburSegmen { pengali: number; jam: number; jumlah: number }
export interface Lembur {
  id: number; karyawan_id: number; karyawan_nama: string; divisi: string;
  tanggal: string; jam_mulai: string; jam_selesai: string; jenis: string; alasan: string;
  status: string; status_label: string; total_jam: number; upah_sejam: number; dasar_upah: number; total_upah: number;
  pola?: string | null; masuk_payroll: boolean; payroll_id?: number | null;
  segmen: LemburSegmen[]; dibuat_pada: string; peringatan?: string | null;
  // Aturan lembur (migrasi 024).
  perintah_id?: number | null;
  realisasi_mulai?: string | null; realisasi_selesai?: string | null;
  durasi_rencana_menit?: number | null; durasi_realisasi_menit?: number | null;
  durasi_dibayar_menit?: number | null;
}
/** Perintah lembur / SPL digital (migrasi 024). */
export interface PerintahLembur {
  id: number; karyawan_id: number; karyawan_nama: string; divisi: string;
  tanggal: string; jam_mulai_rencana: string; jam_selesai_rencana: string;
  tugas: string; dibuat_oleh_id?: number | null; dibuat_oleh_nama?: string | null;
  status: string; dibuat_pada: string;
}
/** Satu baris rekap absensi periode (migrasi 024). */
export interface RekapPeriodeItem {
  karyawan_id: number; nama: string; divisi: string;
  jumlah_hadir: number; jumlah_terlambat: number; total_menit_terlambat: number;
  terlambat_rincian: { tanggal: string; menit: number }[];
  jumlah_alpa: number; tanggal_alpa: string[];
  jumlah_izin: number; jumlah_dinas: number; jumlah_hari_tercatat: number;
}
export interface HariLibur {
  id: number; tanggal: string; nama: string; jenis: string; sumber?: string | null; aktif: boolean; dibuat_pada?: string;
  // Migrasi 024: false = perusahaan menetapkan hari ini BUKAN hari lembur.
  lembur_berlaku: boolean;
}
export interface JenisCuti {
  id: number; kode: string; nama: string; kuota_hari?: number | null; satuan_kuota: string;
  berbayar: boolean; butuh_lampiran: boolean; kategori_lampiran?: string | null;
  khusus_gender?: string | null; pengurang_kuota_tahunan: boolean; aktif: boolean; urutan: number;
}
export interface SaldoCuti {
  id: number; karyawan_id: number; jenis_cuti_id: number; jenis_kode: string; jenis_nama: string;
  tahun: number; kuota_awal: number; dibawa: number; terpakai: number; sisa: number;
}
export interface Kontrak {
  id: number; karyawan_id: number; karyawan_nama: string; divisi: string; jabatan: string;
  jenis: string; nomor_kontrak: string; tanggal_mulai: string; tanggal_selesai?: string | null;
  masa_percobaan_bulan?: number | null; gaji_pokok: number; status: string;
  kontrak_sebelumnya_id?: number | null; kompensasi?: number | null; estimasi_kompensasi: number;
  sisa_hari?: number | null; catatan?: string | null; dibuat_pada: string;
}
export interface Kinerja {
  id: number; karyawan_id?: number; karyawan_nama?: string; divisi?: string; jabatan?: string;
  periode: string; skor: number; catatan: string;
}
export interface RingkasanTim { divisi: string; rata_rata: number; jumlah: number }

/* ---------- Ronde pelengkapan (migrasi 013-017) ---------- */
export interface UpahMinimum {
  id: number; provinsi: string; kabupaten_kota?: string | null;
  tahun: number; nilai: number; aktif: boolean;
}
export interface PeringatanUmk {
  karyawan_id: number; karyawan_nama: string; divisi: string; gaji_pokok: number;
  provinsi: string; kabupaten_kota?: string | null; upah_minimum: number;
  wilayah_label: string; tahun: number;
}
export interface RiwayatKarier {
  id: number; karyawan_id: number; karyawan_nama: string; tanggal_efektif: string;
  jenis: string; dari?: string | null; ke?: string | null; keterangan?: string | null;
  dibuat_pada: string;
}
export interface SuratPeringatan {
  id: number; karyawan_id: number; karyawan_nama: string; tingkat: string;
  tanggal: string; alasan: string; berlaku_sampai: string; status: string;
  status_tampil: string; dibuat_pada: string;
}
export interface KategoriKlaim { id: number; nama: string; aktif: boolean }
export interface Klaim {
  id: number; karyawan_id: number; karyawan_nama: string; divisi: string;
  kategori_id?: number | null; kategori: string; tanggal: string; nominal: number;
  keterangan?: string | null; status: string; status_label: string;
  masuk_payroll: boolean; payroll_id?: number | null; dibuat_pada: string;
}
export interface Kasbon {
  id: number; karyawan_id: number; karyawan_nama: string; divisi: string;
  tanggal: string; nominal: number; cicilan_per_bulan: number;
  total_terbayar: number; sisa: number; status: string;
  keterangan?: string | null; dibuat_pada: string;
}
export interface AuditLog {
  id: number; dibuat_pada: string; pengguna_id?: number | null;
  pengguna_snapshot?: string | null; aksi: string; entitas: string;
  entitas_id?: number | null; ringkasan: string;
}
export interface RekapPajak {
  karyawan_id: number; karyawan_nama: string; status_ptkp?: string | null;
  jumlah_bulan: number; total_bruto: number; biaya_jabatan: number;
  iuran_karyawan: number; total_pengurang: number; pph_terutang: number;
  pph_dibayar: number; selisih: number; sumber_pph: string;
}
export interface ImporHasil {
  total: number; berhasil: number; gagal: number;
  rincian: { baris: number; berhasil: boolean; pesan: string }[];
}

/** Respons list bisa berupa array langsung atau {data:[...]} — normalkan. */
export function asList<T>(res: unknown): T[] {
  if (Array.isArray(res)) return res as T[];
  if (res && typeof res === "object" && Array.isArray((res as { data?: unknown }).data))
    return (res as { data: T[] }).data;
  return [];
}

// ---------- Cabang, THR, pesangon, pelatihan, PDP (migrasi 018-022) ----------
export interface Cabang {
  id: number; nama: string; kota: string; alamat?: string | null;
  aktif: boolean; dibuat_pada: string; diubah_pada: string;
}
export interface CabangRingkasan { cabang_id: number | null; nama: string; jumlah: number }
export interface JadwalThr {
  id: number; tahun: number; tanggal_bayar: string; keterangan?: string | null;
  status: string; jumlah_penerima: number; total_nominal: number;
  dibuat_pada: string; diubah_pada: string; dibayar_pada?: string | null;
}
export interface ThrPenerima {
  id: number; jadwal_id: number; karyawan_id: number; karyawan_nama: string;
  divisi: string; masa_kerja_bulan: number; upah_sebulan: number;
  nominal: number; payroll_id?: number | null;
}
export interface BandPesangon { id: number; min_bulan: number; max_bulan: number | null; jumlah_bulan: number }
export interface AlasanPhk {
  id: number; kode: string; nama: string; pengali_pesangon: number;
  pengali_upmk: number; keterangan?: string | null; aktif: boolean;
}
export interface ReferensiPesangon { band_pesangon: BandPesangon[]; band_upmk: BandPesangon[]; alasan: AlasanPhk[] }
export interface PesangonHitung {
  karyawan_id: number; karyawan_nama: string; tanggal_phk: string;
  alasan_kode: string; alasan_nama: string;
  pengali_pesangon: number; pengali_upmk: number;
  masa_kerja_bulan: number; upah_sebulan: number;
  bulan_pesangon: number; nominal_pesangon: number;
  bulan_upmk: number; nominal_upmk: number;
  penggantian_hak: number; total: number;
}
export interface Pesangon extends PesangonHitung {
  id: number; status: string; keterangan?: string | null;
  dibuat_pada: string; diubah_pada: string;
}
export interface Pelatihan {
  id: number; karyawan_id: number; karyawan_nama: string; divisi: string;
  nama_pelatihan: string; penyelenggara: string;
  tanggal_mulai: string; tanggal_selesai: string;
  nomor_sertifikat?: string | null; berlaku_sampai?: string | null;
  status_sertifikat: string; keterangan?: string | null;
  dibuat_pada: string; diubah_pada: string;
}
export interface PermintaanPdp {
  id: number; karyawan_id?: number | null; subjek_nama: string; jenis: string;
  tanggal: string; keterangan?: string | null; status: string;
  ditangani_oleh?: string | null; tanggal_selesai?: string | null;
  dibuat_pada: string; diubah_pada: string;
}
