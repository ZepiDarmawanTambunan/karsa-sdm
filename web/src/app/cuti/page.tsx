"use client";
import { useCallback, useEffect, useState } from "react";
import AppShell, { PageHead, ErrorBox } from "@/components/AppShell";
import DokumenPanel from "@/components/DokumenPanel";
import { api, asList, downloadWithAuth, errMsg, KATEGORI_CUTI, type Dokumen, type Karyawan, type PengajuanCuti } from "@/lib/api";
import { useAuth } from "@/store/auth";

/** Durasi inklusif dalam hari dari tanggal mulai s/d selesai (YYYY-MM-DD). */
function durasiHari(mulai: string, selesai: string): number {
  const a = new Date(`${mulai}T00:00:00`);
  const b = new Date(`${selesai}T00:00:00`);
  if (Number.isNaN(a.getTime()) || Number.isNaN(b.getTime())) return 0;
  return Math.floor((b.getTime() - a.getTime()) / 86400000) + 1;
}

export default function CutiPage() {
  const user = useAuth((s) => s.user);
  const isKaryawan = (user?.peran || "").toLowerCase().includes("karyawan");
  const isAdminHR = (user?.peran || "") === "Admin HR";
  const [list, setList] = useState<PengajuanCuti[]>([]);
  const [lampiran, setLampiran] = useState<Record<number, number>>({});
  const [panelCutiId, setPanelCutiId] = useState<number | null>(null);
  const [karyawan, setKaryawan] = useState<Karyawan[]>([]);
  const [status, setStatus] = useState("");
  const [error, setError] = useState("");
  const [notice, setNotice] = useState("");
  const [form, setForm] = useState({ karyawan_id: 0, jenis: "Cuti Tahunan", tanggal_mulai: "", tanggal_selesai: "", alasan: "" });
  const [showForm, setShowForm] = useState(false);

  const load = useCallback(async () => {
    try {
      const q = status ? `?status=${encodeURIComponent(status)}` : "";
      const cutiList = asList<PengajuanCuti>(await api.get(`/cuti${q}`));
      setList(cutiList);
      const ks = asList<Karyawan>(await api.get("/karyawan"));
      setKaryawan(ks);
      setForm((f) => ({ ...f, karyawan_id: f.karyawan_id || (ks[0]?.id ?? 0) }));
      setError("");
      // Jumlah lampiran aktif per pengajuan (untuk penanda & lencana Sakit).
      // Kegagalan di sini ditampilkan terbuka lewat banner error halaman.
      try {
        const entries = await Promise.all(cutiList.map(async (c) => {
          const docs = asList<Dokumen>(await api.get(`/cuti/${c.id}/dokumen`));
          return [c.id, docs.length] as const;
        }));
        setLampiran(Object.fromEntries(entries));
      } catch (e) { setError(`Lampiran cuti gagal dimuat: ${errMsg(e)}`); }
    } catch (e) { setError(errMsg(e)); }
  }, [status]);
  useEffect(() => { load(); }, [load]);

  async function ajukan(e: React.FormEvent) {
    e.preventDefault();
    // Validasi dasar di klien: rentang tanggal harus masuk akal.
    if (form.tanggal_mulai && form.tanggal_selesai && form.tanggal_selesai < form.tanggal_mulai) {
      setError("Tanggal selesai tidak boleh lebih awal dari tanggal mulai.");
      return;
    }
    try { await api.post("/cuti", form); setNotice("Pengajuan cuti terkirim."); setShowForm(false); load(); }
    catch (err) { setError(errMsg(err)); }
  }
  async function putuskan(id: number, s: "Disetujui" | "Ditolak") {
    try { await api.put(`/cuti/${id}/status`, { status: s }); setNotice(`Pengajuan ${s === "Disetujui" ? "disetujui" : "ditolak"}.`); load(); }
    catch (err) { setError(errMsg(err)); }
  }
  async function ekspor() {
    try { await downloadWithAuth("/cuti/export", "pengajuan-cuti.csv"); setNotice("Berkas CSV diunduh."); }
    catch (err) { setError(errMsg(err)); }
  }

  return (
    <AppShell>
      <PageHead title="Cuti & Izin" sub="Pengajuan, persetujuan, dan ekspor data cuti.">
        <div className="rowflex">
          <button className="btn ghost" onClick={ekspor}>⬇ Ekspor CSV</button>
          <button className="btn" onClick={() => setShowForm(!showForm)}>+ Ajukan Cuti</button>
        </div>
      </PageHead>
      <ErrorBox error={error} />
      {notice && <div className="notice">✅ {notice}</div>}

      {showForm && (
        <div className="card" style={{ marginBottom: 18 }}>
          <h2 style={{ marginTop: 0 }}>Form Pengajuan Cuti</h2>
          <form onSubmit={ajukan}>
            <div className="formgrid">
              <div><label>Karyawan</label>
                <select value={form.karyawan_id} onChange={(e) => setForm({ ...form, karyawan_id: Number(e.target.value) })}>
                  {karyawan.map((k) => <option key={k.id} value={k.id}>{k.nama}{k.status === "Nonaktif" ? " (Nonaktif)" : ""}</option>)}
                </select>
              </div>
              <div><label>Jenis</label>
                <select value={form.jenis} onChange={(e) => setForm({ ...form, jenis: e.target.value })}>
                  <option>Cuti Tahunan</option><option>Sakit</option><option>Izin</option><option>Cuti Melahirkan</option><option>Lainnya</option>
                </select>
              </div>
              <div><label>Tanggal Mulai</label><input type="date" required value={form.tanggal_mulai} onChange={(e) => setForm({ ...form, tanggal_mulai: e.target.value })} /></div>
              <div><label>Tanggal Selesai</label><input type="date" required value={form.tanggal_selesai} onChange={(e) => setForm({ ...form, tanggal_selesai: e.target.value })} /></div>
              <div className="full"><label>Alasan</label><textarea rows={3} required value={form.alasan} onChange={(e) => setForm({ ...form, alasan: e.target.value })} /></div>
            </div>
            <div className="rowflex" style={{ marginTop: 14 }}>
              <button className="btn" type="submit">Kirim Pengajuan</button>
              <button className="btn ghost" type="button" onClick={() => setShowForm(false)}>Batal</button>
            </div>
          </form>
        </div>
      )}

      <div className="card">
        <div className="toolbar">
          <div>
            <label>Filter Status</label>
            <select value={status} onChange={(e) => setStatus(e.target.value)}>
              <option value="">Semua Status</option>
              <option>Menunggu</option><option>Disetujui</option><option>Ditolak</option>
            </select>
          </div>
        </div>
        {list.length === 0 ? <div className="empty">Tidak ada pengajuan pada filter ini.</div> : (
          <div style={{ overflowX: "auto" }}>
            <table>
              <thead><tr><th>Karyawan</th><th>Divisi</th><th>Jenis</th><th>Mulai</th><th>Selesai</th><th>Alasan</th><th>Status</th><th>Lampiran</th>{!isKaryawan && <th>Aksi</th>}</tr></thead>
              <tbody>
                {list.map((c) => {
                  const jumlahLampiran = lampiran[c.id];
                  // Aturan backend: Sakit >1 hari (inklusif) belum bisa disetujui
                  // tanpa lampiran aktif — tandai sejak di daftar, hanya saat Menunggu.
                  const belumBisaDisetujui =
                    c.status === "Menunggu" &&
                    (c.jenis || "").trim().toLowerCase() === "sakit" &&
                    durasiHari(c.tanggal_mulai, c.tanggal_selesai) > 1 &&
                    jumlahLampiran === 0;
                  return (
                  <tr key={c.id}>
                    <td><b>{c.karyawan_nama || `#${c.karyawan_id}`}</b></td><td>{c.divisi || "—"}</td><td>{c.jenis}</td>
                    <td>{c.tanggal_mulai}</td><td>{c.tanggal_selesai}</td><td>{c.alasan}</td>
                    <td><span className={`chip ${c.status === "Disetujui" ? "disetujui" : c.status === "Ditolak" ? "ditolak" : "menunggu"}`}>{c.status}</span></td>
                    <td>
                      <div>📎 {jumlahLampiran === undefined ? "…" : `${jumlahLampiran} lampiran`}</div>
                      <div className="rowflex" style={{ marginTop: 6 }}>
                        <button className="btn small mustard" onClick={() => setPanelCutiId((p) => (p === c.id ? null : c.id))}>
                          {panelCutiId === c.id ? "Tutup Dokumen" : "Dokumen"}
                        </button>
                      </div>
                      {belumBisaDisetujui && (
                        <div style={{ marginTop: 6 }}>
                          <span className="chip ditolak">Belum ada Surat Dokter — belum bisa disetujui</span>
                        </div>
                      )}
                    </td>
                    {!isKaryawan && (
                      <td>
                        <div className="rowflex">
                          <button className="btn small olive" disabled={c.status !== "Menunggu"} onClick={() => putuskan(c.id, "Disetujui")}>Setujui</button>
                          <button className="btn small brick" disabled={c.status !== "Menunggu"} onClick={() => putuskan(c.id, "Ditolak")}>Tolak</button>
                        </div>
                      </td>
                    )}
                  </tr>
                  );
                })}
              </tbody>
            </table>
          </div>
        )}
        {isKaryawan && <p style={{ fontSize: 13 }}>Peran Karyawan hanya dapat melihat & mengajukan cuti; persetujuan dilakukan Admin HR / Manajer.</p>}
      </div>

      {panelCutiId !== null && (() => {
        const terpilih = list.find((c) => c.id === panelCutiId);
        return (
          <div style={{ marginTop: 18 }}>
            <h2 style={{ marginBottom: 0 }}>
              Lampiran — {terpilih ? `${terpilih.karyawan_nama || `#${terpilih.karyawan_id ?? ""}`} • ${terpilih.jenis} (${terpilih.tanggal_mulai} s/d ${terpilih.tanggal_selesai})` : `Pengajuan #${panelCutiId}`}
            </h2>
            <DokumenPanel
              key={panelCutiId}
              pemilikTipe="CUTI"
              pemilikId={panelCutiId}
              kategoriList={KATEGORI_CUTI}
              bisaUnggah={!!user}
              bisaArsip={isAdminHR}
              onBerubah={() => { load(); }}
            />
          </div>
        );
      })()}
    </AppShell>
  );
}
