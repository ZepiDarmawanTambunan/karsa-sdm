"use client";
import { useCallback, useEffect, useState } from "react";
import AppShell, { PageHead, ErrorBox } from "@/components/AppShell";
import { api, asList, downloadWithAuth, errMsg, type Karyawan, type PengajuanCuti } from "@/lib/api";
import { useAuth } from "@/store/auth";

export default function CutiPage() {
  const user = useAuth((s) => s.user);
  const isKaryawan = (user?.peran || "").toLowerCase().includes("karyawan");
  const [list, setList] = useState<PengajuanCuti[]>([]);
  const [karyawan, setKaryawan] = useState<Karyawan[]>([]);
  const [status, setStatus] = useState("");
  const [error, setError] = useState("");
  const [notice, setNotice] = useState("");
  const [form, setForm] = useState({ karyawan_id: 0, jenis: "Cuti Tahunan", tanggal_mulai: "", tanggal_selesai: "", alasan: "" });
  const [showForm, setShowForm] = useState(false);

  const load = useCallback(async () => {
    try {
      const q = status ? `?status=${encodeURIComponent(status)}` : "";
      setList(asList<PengajuanCuti>(await api.get(`/cuti${q}`)));
      const ks = asList<Karyawan>(await api.get("/karyawan"));
      setKaryawan(ks);
      setForm((f) => ({ ...f, karyawan_id: f.karyawan_id || (ks[0]?.id ?? 0) }));
      setError("");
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
              <thead><tr><th>Karyawan</th><th>Divisi</th><th>Jenis</th><th>Mulai</th><th>Selesai</th><th>Alasan</th><th>Status</th>{!isKaryawan && <th>Aksi</th>}</tr></thead>
              <tbody>
                {list.map((c) => (
                  <tr key={c.id}>
                    <td><b>{c.karyawan_nama || `#${c.karyawan_id}`}</b></td><td>{c.divisi || "—"}</td><td>{c.jenis}</td>
                    <td>{c.tanggal_mulai}</td><td>{c.tanggal_selesai}</td><td>{c.alasan}</td>
                    <td><span className={`chip ${c.status === "Disetujui" ? "disetujui" : c.status === "Ditolak" ? "ditolak" : "menunggu"}`}>{c.status}</span></td>
                    {!isKaryawan && (
                      <td>
                        <div className="rowflex">
                          <button className="btn small olive" disabled={c.status !== "Menunggu"} onClick={() => putuskan(c.id, "Disetujui")}>Setujui</button>
                          <button className="btn small brick" disabled={c.status !== "Menunggu"} onClick={() => putuskan(c.id, "Ditolak")}>Tolak</button>
                        </div>
                      </td>
                    )}
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        )}
        {isKaryawan && <p style={{ fontSize: 13 }}>Peran Karyawan hanya dapat melihat & mengajukan cuti; persetujuan dilakukan Admin HR / Manajer.</p>}
      </div>
    </AppShell>
  );
}
