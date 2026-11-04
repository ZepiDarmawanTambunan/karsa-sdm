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

export const api = {
  get: <T>(p: string) => request<T>(p),
  post: <T>(p: string, body?: unknown) =>
    request<T>(p, { method: "POST", body: body ? JSON.stringify(body) : undefined }),
  put: <T>(p: string, body?: unknown) =>
    request<T>(p, { method: "PUT", body: body ? JSON.stringify(body) : undefined }),
  requestDelete: <T>(p: string) => request<T>(p, { method: "DELETE" }),
  upload,
  unduh,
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
}
export interface Karyawan {
  id: number; nama: string; email: string; telepon: string; divisi: string;
  jabatan: string; status: string; tanggal_masuk: string; gaji_pokok: number;
}
export interface Absensi {
  id: number; karyawan_id: number; karyawan_nama: string; divisi: string; tanggal: string;
  jam_masuk: string; jam_keluar: string; status: string; lembur_jam: number;
  jadwal_nama?: string | null; jadwal_masuk?: string | null; jadwal_keluar?: string | null;
  keterangan?: string | null;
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
}
export interface Payroll {
  id: number; karyawan_nama: string; divisi: string; jabatan?: string; periode: string;
  gaji_pokok: number; tunjangan: number; bpjs_kesehatan: number;
  bpjs_ketenagakerjaan: number; pph21: number; gaji_bersih: number; status: string;
}
export interface Lowongan { id: number; posisi?: string; judul?: string; divisi?: string; status?: string; jumlah_pelamar?: number; jumlah_kandidat?: number }
export interface Kandidat {
  id: number; nama: string; email?: string; telepon?: string; posisi?: string;
  lowongan_id?: number; tahap: string;
}
export type PemilikDokumen = "KARYAWAN" | "KANDIDAT" | "CUTI" | "DINAS";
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
/** Segmen path daftar dokumen per tipe pemilik (DINAS -> /perjalanan). */
const SEGMEN_DOKUMEN: Record<PemilikDokumen, string> = {
  KARYAWAN: "karyawan", KANDIDAT: "kandidat", CUTI: "cuti", DINAS: "perjalanan",
};
export function pathDokumen(pemilikTipe: PemilikDokumen, pemilikId: number): string {
  return `/${SEGMEN_DOKUMEN[pemilikTipe]}/${pemilikId}/dokumen`;
}
export interface Perjalanan {
  id: number; karyawan_id: number; karyawan_nama?: string; divisi?: string; jabatan?: string;
  tujuan: string; keperluan: string; tanggal_berangkat: string; tanggal_kembali: string;
  jumlah_hari: number; biaya_transport: number; biaya_penginapan: number; uang_harian: number;
  total_biaya: number; status: string; dibuat_pada: string;
}
export interface Kinerja {
  id: number; karyawan_id?: number; karyawan_nama?: string; divisi?: string; jabatan?: string;
  periode: string; skor: number; catatan: string;
}
export interface RingkasanTim { divisi: string; rata_rata: number; jumlah: number }

/** Respons list bisa berupa array langsung atau {data:[...]} — normalkan. */
export function asList<T>(res: unknown): T[] {
  if (Array.isArray(res)) return res as T[];
  if (res && typeof res === "object" && Array.isArray((res as { data?: unknown }).data))
    return (res as { data: T[] }).data;
  return [];
}
