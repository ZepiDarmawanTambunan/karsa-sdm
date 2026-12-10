"use client";
import { useCallback, useEffect, useRef, useState } from "react";
import {
  api, asList, errMsg, pathDokumen,
  type Dokumen, type PemilikDokumen,
} from "@/lib/api";

// Batas & ekstensi sama dengan kontrak backend (backend tetap penegak
// utama; validasi di sini hanya agar kegagalan jelas tanpa memanggil API).
const MAKS_UKURAN = 5 * 1024 * 1024; // 5 MB
const EKSTENSI_DASAR = ["pdf", "jpg", "jpeg", "png"];
const EKSTENSI_TAMBAHAN_KANDIDAT = ["doc", "docx"];

export function formatUkuran(ukuran: number): string {
  if (!Number.isFinite(ukuran) || ukuran < 0) return "—";
  if (ukuran < 1024) return `${ukuran} B`;
  if (ukuran < 1024 * 1024) return `${(ukuran / 1024).toFixed(1).replace(".", ",")} KB`;
  return `${(ukuran / (1024 * 1024)).toFixed(1).replace(".", ",")} MB`;
}

function formatTanggal(iso: string): string {
  if (!iso) return "—";
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) return iso;
  return d.toLocaleString("id-ID", { dateStyle: "medium", timeStyle: "short" });
}

function ekstensiDiizinkan(pemilikTipe: PemilikDokumen): string[] {
  return pemilikTipe === "KANDIDAT"
    ? [...EKSTENSI_DASAR, ...EKSTENSI_TAMBAHAN_KANDIDAT]
    : EKSTENSI_DASAR;
}

export interface DokumenPanelProps {
  pemilikTipe: PemilikDokumen;
  pemilikId: number;
  kategoriList: string[];
  bisaUnggah: boolean;
  bisaArsip: boolean;
  /** Dipanggil setelah unggah/arsip berhasil agar penanda di halaman induk segar. */
  onBerubah?: () => void;
}

export default function DokumenPanel({
  pemilikTipe, pemilikId, kategoriList, bisaUnggah, bisaArsip, onBerubah,
}: DokumenPanelProps) {
  const [list, setList] = useState<Dokumen[]>([]);
  const [memuat, setMemuat] = useState(false);
  const [error, setError] = useState("");
  const [notice, setNotice] = useState("");
  const [kategori, setKategori] = useState(kategoriList[0] || "");
  const [berkas, setBerkas] = useState<File | null>(null);
  const [mengunggah, setMengunggah] = useState(false);
  const [mengunduhId, setMengunduhId] = useState<number | null>(null);
  const [mengarsipId, setMengarsipId] = useState<number | null>(null);
  const inputBerkas = useRef<HTMLInputElement | null>(null);

  // Kategori terpilih mengikuti daftar kategori pemilik yang sedang dibuka.
  useEffect(() => { setKategori(kategoriList[0] || ""); }, [kategoriList, pemilikTipe, pemilikId]);

  const load = useCallback(async () => {
    if (!pemilikId) { setList([]); return; }
    setMemuat(true);
    try {
      // Admin HR (bisaArsip) juga menerima dokumen terarsip agar
      // dapat dipulihkan dari seksi "Dokumen Terarsip" di bawah.
      const path = pathDokumen(pemilikTipe, pemilikId) + (bisaArsip ? "?termasuk_arsip=true" : "");
      setList(asList<Dokumen>(await api.get(path)));
      setError("");
    } catch (e) { setError(errMsg(e)); }
    finally { setMemuat(false); }
  }, [pemilikTipe, pemilikId, bisaArsip]);

  useEffect(() => { load(); }, [load]);

  async function unduhDokumen(d: Dokumen) {
    setMengunduhId(d.id); setError("");
    try { await api.unduh(`/dokumen/${d.id}/unduh`, d.nama_asli); }
    catch (e) { setError(errMsg(e)); }
    finally { setMengunduhId(null); }
  }

  async function arsipkan(d: Dokumen) {
    const ok = window.confirm(
      `Arsipkan dokumen "${d.nama_asli}"?\n\nDokumen terarsip tidak lagi tampil dalam daftar aktif dan tidak dihitung sebagai lampiran. ` +
      `Dokumen yang diarsipkan dapat dipulihkan kembali oleh Admin HR.`);
    if (!ok) return;
    setMengarsipId(d.id); setError(""); setNotice("");
    try {
      await api.requestDelete(`/dokumen/${d.id}`);
      setNotice(`Dokumen "${d.nama_asli}" diarsipkan. Dokumen ini kini ada di seksi "Dokumen Terarsip" di bawah dan dapat dipulihkan dari sana.`);
      await load();
      onBerubah?.();
    } catch (e) { setError(errMsg(e)); }
    finally { setMengarsipId(null); }
  }

  const [memulihkanId, setMemulihkanId] = useState<number | null>(null);

  async function pulihkan(d: Dokumen) {
    setMemulihkanId(d.id); setError(""); setNotice("");
    try {
      await api.put(`/dokumen/${d.id}/pulihkan`, {});
      setNotice(`Dokumen "${d.nama_asli}" dipulihkan dan kembali tampil dalam daftar aktif.`);
      await load();
      onBerubah?.();
    } catch (e) { setError(errMsg(e)); }
    finally { setMemulihkanId(null); }
  }

  /** Validasi klien sebelum kirim — mengembalikan pesan error lokal atau null. */
  function validasiBerkas(f: File | null): string | null {
    if (!f) return "Pilih berkas terlebih dahulu sebelum mengunggah.";
    if (!kategori) return "Pilih kategori dokumen terlebih dahulu.";
    const titik = f.name.lastIndexOf(".");
    const ext = titik >= 0 ? f.name.slice(titik + 1).toLowerCase() : "";
    const diizinkan = ekstensiDiizinkan(pemilikTipe);
    if (!ext || !diizinkan.includes(ext)) {
      return `Ekstensi berkas "${ext ? `.${ext}` : "(tanpa ekstensi)"}" tidak diizinkan. Ekstensi yang diizinkan: ${diizinkan.join(", ")}.`;
    }
    if (f.size <= 0) return "Berkas yang dipilih kosong (0 byte) — pilih berkas lain.";
    if (f.size > MAKS_UKURAN) {
      return `Ukuran berkas ${formatUkuran(f.size)} melebihi batas maksimal 5 MB — pilih berkas yang lebih kecil.`;
    }
    return null;
  }

  async function unggah(e: React.FormEvent) {
    e.preventDefault();
    setError(""); setNotice("");
    const pesanValidasi = validasiBerkas(berkas);
    if (pesanValidasi) { setError(pesanValidasi); return; }
    if (!berkas) return; // sudah ditangani validasiBerkas di atas
    const fd = new FormData();
    fd.append("kategori", kategori);
    fd.append("file", berkas);
    setMengunggah(true);
    try {
      const hasil = await api.upload<Dokumen>(pathDokumen(pemilikTipe, pemilikId), fd);
      setNotice(`Dokumen "${hasil?.nama_asli || berkas.name}" berhasil diunggah.`);
      setBerkas(null);
      if (inputBerkas.current) inputBerkas.current.value = "";
      await load();
      onBerubah?.();
    } catch (err) { setError(errMsg(err)); }
    finally { setMengunggah(false); }
  }

  const accept = ekstensiDiizinkan(pemilikTipe).map((x) => `.${x}`).join(",");
  const aktif = list.filter((d) => d.aktif);
  const terarsip = list.filter((d) => !d.aktif);

  return (
    <div className="card" style={{ marginTop: 14 }}>
      <h3 style={{ marginTop: 0 }}>📎 Dokumen</h3>
      {error && <div className="banner">⚠️ {error}</div>}
      {notice && <div className="notice">✅ {notice}</div>}

      {memuat ? (
        <div className="empty">Memuat dokumen…</div>
      ) : aktif.length === 0 ? (
        <div className="empty">Belum ada dokumen aktif.</div>
      ) : (
        <div style={{ overflowX: "auto" }}>
          <table>
            <thead><tr><th>Nama Berkas</th><th>Kategori</th><th>Ukuran</th><th>Diunggah Oleh</th><th>Tanggal</th><th>Aksi</th></tr></thead>
            <tbody>
              {aktif.map((d) => (
                <tr key={d.id}>
                  <td><b>{d.nama_asli}</b></td>
                  <td><span className="chip default">{d.kategori}</span></td>
                  <td>{formatUkuran(d.ukuran)}</td>
                  <td>{d.diupload_oleh || "—"}</td>
                  <td>{formatTanggal(d.dibuat_pada)}</td>
                  <td>
                    <div className="rowflex">
                      <button className="btn small mustard" type="button" disabled={mengunduhId === d.id} onClick={() => unduhDokumen(d)}>
                        {mengunduhId === d.id ? "Mengunduh…" : "Unduh"}
                      </button>
                      {bisaArsip && (
                        <button className="btn small brick" type="button" disabled={mengarsipId === d.id} onClick={() => arsipkan(d)}>
                          {mengarsipId === d.id ? "Mengarsipkan…" : "Arsipkan"}
                        </button>
                      )}
                    </div>
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}

      {bisaArsip && terarsip.length > 0 && (
        <div style={{ marginTop: 16 }}>
          <h4 style={{ margin: "0 0 8px" }}>🗄️ Dokumen Terarsip</h4>
          <div style={{ overflowX: "auto" }}>
            <table>
              <thead><tr><th>Nama Berkas</th><th>Kategori</th><th>Ukuran</th><th>Diunggah Oleh</th><th>Tanggal</th><th>Aksi</th></tr></thead>
              <tbody>
                {terarsip.map((d) => (
                  <tr key={d.id} style={{ opacity: 0.75 }}>
                    <td><b>{d.nama_asli}</b></td>
                    <td><span className="chip default">{d.kategori}</span></td>
                    <td>{formatUkuran(d.ukuran)}</td>
                    <td>{d.diupload_oleh || "—"}</td>
                    <td>{formatTanggal(d.dibuat_pada)}</td>
                    <td>
                      <button className="btn small olive" type="button" disabled={memulihkanId === d.id} onClick={() => pulihkan(d)}>
                        {memulihkanId === d.id ? "Memulihkan…" : "Pulihkan"}
                      </button>
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        </div>
      )}

      {bisaUnggah ? (
        <form onSubmit={unggah} style={{ marginTop: 14 }}>
          <div className="formgrid">
            <div>
              <label>Kategori Dokumen</label>
              <select value={kategori} onChange={(e) => setKategori(e.target.value)}>
                {kategoriList.map((k) => <option key={k} value={k}>{k}</option>)}
              </select>
            </div>
            <div>
              <label>Berkas (maks 5 MB; {ekstensiDiizinkan(pemilikTipe).join(", ")})</label>
              <input
                ref={inputBerkas}
                type="file"
                accept={accept}
                onChange={(e) => setBerkas(e.target.files?.[0] || null)}
              />
            </div>
          </div>
          <div className="rowflex" style={{ marginTop: 12 }}>
            <button className="btn" type="submit" disabled={mengunggah}>
              {mengunggah ? "Mengunggah…" : "Unggah Dokumen"}
            </button>
          </div>
        </form>
      ) : (
        <p style={{ fontSize: 13, marginTop: 12 }}>Peran Anda hanya dapat melihat &amp; mengunduh dokumen.</p>
      )}
    </div>
  );
}
