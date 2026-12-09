"use client";
import { useCallback, useEffect, useState } from "react";
import AppShell, { PageHead, ErrorBox } from "@/components/AppShell";
import { api, asList, errMsg, type AuditLog, type Karyawan, type PermintaanPdp } from "@/lib/api";
import { useAuth } from "@/store/auth";

export default function AuditPage() {
  const user = useAuth((s) => s.user);
  const isAdminHR = (user?.peran || "") === "Admin HR";
  const [rows, setRows] = useState<AuditLog[]>([]);
  const [entitasList, setEntitasList] = useState<string[]>([]);
  const [entitas, setEntitas] = useState("");
  const [cari, setCari] = useState("");
  const [error, setError] = useState("");
  const [tab, setTab] = useState<"audit" | "pdp">("audit");
  const [pdp, setPdp] = useState<PermintaanPdp[]>([]);
  const [karyawanList, setKaryawanList] = useState<Karyawan[]>([]);
  const [pdpForm, setPdpForm] = useState({ karyawan_id: 0, subjek_nama: "", jenis: "AKSES", tanggal: "", keterangan: "" });
  const [pdpNotice, setPdpNotice] = useState("");

  const loadPdp = useCallback(async () => {
    if (!isAdminHR) return;
    try {
      setPdp(asList<PermintaanPdp>(await api.get("/pdp")));
      setKaryawanList(asList<Karyawan>(await api.get("/karyawan")));
    } catch (e) { setError(errMsg(e)); }
  }, [isAdminHR]);
  useEffect(() => { if (tab === "pdp") loadPdp(); }, [tab, loadPdp]);

  async function buatPdp(e: React.FormEvent) {
    e.preventDefault();
    try {
      await api.post("/pdp", { ...pdpForm, karyawan_id: pdpForm.karyawan_id || null });
      setPdpNotice("Permintaan PDP tercatat (status MENUNGGU).");
      setPdpForm({ karyawan_id: 0, subjek_nama: "", jenis: "AKSES", tanggal: "", keterangan: "" });
      loadPdp();
    } catch (err) { setError(errMsg(err)); }
  }
  async function statusPdp(id: number, status: string) {
    try { await api.put(`/pdp/${id}/status`, { status }); loadPdp(); }
    catch (err) { setError(errMsg(err)); }
  }

  const load = useCallback(async () => {
    if (!isAdminHR) return;
    try {
      const params = new URLSearchParams();
      if (entitas) params.set("entitas", entitas);
      if (cari) params.set("cari", cari);
      setRows(asList<AuditLog>(await api.get(`/audit?${params.toString()}`)));
      setError("");
    } catch (e) { setError(errMsg(e)); }
  }, [isAdminHR, entitas, cari]);
  useEffect(() => { load(); }, [load]);
  useEffect(() => {
    if (!isAdminHR) return;
    (async () => { try { setEntitasList(asList<string>(await api.get("/audit/entitas"))); } catch { /* abaikan */ } })();
  }, [isAdminHR]);

  if (!isAdminHR) {
    return (
      <AppShell>
        <PageHead title="Audit Log" sub="Jejak aksi penting di sistem." />
        <div className="card"><div className="empty">Halaman ini hanya dapat diakses oleh Admin HR. Peran Anda saat ini: <b>{user?.peran || "—"}</b>.</div></div>
      </AppShell>
    );
  }

  return (
    <AppShell>
      <PageHead title="Audit & PDP" sub="Jejak aksi penting sistem dan penanganan permintaan hak subjek data (UU PDP). Penulisan audit tidak pernah menggagalkan aksi utama." />
      <ErrorBox error={error} />
      <div className="rowflex" style={{ marginBottom: 14 }}>
        <button className={`btn ${tab === "audit" ? "" : "ghost"}`} onClick={() => setTab("audit")}>Audit Log</button>
        <button className={`btn ${tab === "pdp" ? "" : "ghost"}`} onClick={() => setTab("pdp")}>Permintaan PDP</button>
      </div>
      {tab === "pdp" && (
        <>
          {pdpNotice && <div className="notice">✅ {pdpNotice}</div>}
          <div className="card" style={{ marginBottom: 18 }}>
            <h2 style={{ marginTop: 0 }}>Catat Permintaan PDP</h2>
            <form onSubmit={buatPdp}>
              <div className="formgrid">
                <div><label>Subjek (nama)</label><input required value={pdpForm.subjek_nama} onChange={(e) => setPdpForm({ ...pdpForm, subjek_nama: e.target.value })} /></div>
                <div><label>Terkait Karyawan (opsional)</label>
                  <select value={pdpForm.karyawan_id} onChange={(e) => setPdpForm({ ...pdpForm, karyawan_id: Number(e.target.value) })}>
                    <option value={0}>— bukan karyawan / tidak terkait —</option>
                    {karyawanList.map((k) => <option key={k.id} value={k.id}>{k.nama}</option>)}
                  </select>
                </div>
                <div><label>Jenis Hak</label>
                  <select value={pdpForm.jenis} onChange={(e) => setPdpForm({ ...pdpForm, jenis: e.target.value })}>
                    <option value="AKSES">Akses</option><option value="PERBAIKAN">Perbaikan</option>
                    <option value="PENGHAPUSAN">Penghapusan</option><option value="KEBERATAN">Keberatan</option>
                  </select>
                </div>
                <div><label>Tanggal Permintaan</label><input type="date" required value={pdpForm.tanggal} onChange={(e) => setPdpForm({ ...pdpForm, tanggal: e.target.value })} /></div>
                <div><label>Keterangan</label><input value={pdpForm.keterangan} onChange={(e) => setPdpForm({ ...pdpForm, keterangan: e.target.value })} /></div>
              </div>
              <div style={{ marginTop: 12 }}><button className="btn" type="submit">Catat Permintaan</button></div>
            </form>
            <p style={{ fontSize: 13, marginBottom: 0 }}>Status <b>SELESAI</b> pada jenis PENGHAPUSAN hanya mencatat proses selesai — data inti karyawan <b>tidak dihapus fisik</b> oleh sistem. Tindak lanjutnya adalah penonaktifan/anonimisasi manual oleh Admin HR di luar sistem.</p>
          </div>
          <div className="card">
            <h2 style={{ marginTop: 0 }}>Daftar Permintaan PDP</h2>
            {pdp.length === 0 ? <div className="empty">Belum ada permintaan PDP.</div> : (
              <div style={{ overflowX: "auto" }}>
                <table>
                  <thead><tr><th>Subjek</th><th>Jenis</th><th>Tanggal</th><th>Keterangan</th><th>Status</th><th>Ditangani Oleh</th><th>Selesai</th><th>Aksi</th></tr></thead>
                  <tbody>
                    {pdp.map((p) => (
                      <tr key={p.id}>
                        <td><b>{p.subjek_nama}</b></td><td>{p.jenis}</td><td>{p.tanggal}</td>
                        <td>{p.keterangan || "—"}</td>
                        <td><span className={`chip ${p.status === "SELESAI" ? "disetujui" : p.status === "DITOLAK" ? "ditolak" : "menunggu"}`}>{p.status}</span></td>
                        <td>{p.ditangani_oleh || "—"}</td><td>{p.tanggal_selesai || "—"}</td>
                        <td>
                          <div className="rowflex">
                            {p.status === "MENUNGGU" && <button className="btn small mustard" onClick={() => statusPdp(p.id, "DIPROSES")}>Proses</button>}
                            {p.status !== "SELESAI" && p.status !== "DITOLAK" && <button className="btn small olive" onClick={() => statusPdp(p.id, "SELESAI")}>Selesai</button>}
                            {p.status !== "SELESAI" && p.status !== "DITOLAK" && <button className="btn small brick" onClick={() => statusPdp(p.id, "DITOLAK")}>Tolak</button>}
                          </div>
                        </td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>
            )}
          </div>
        </>
      )}
      {tab === "audit" && (
      <div className="card">
        <div className="toolbar">
          <div>
            <label>Entitas</label>
            <select value={entitas} onChange={(e) => setEntitas(e.target.value)}>
              <option value="">Semua Entitas</option>
              {entitasList.map((e) => <option key={e} value={e}>{e}</option>)}
            </select>
          </div>
          <div style={{ flex: 1, minWidth: 220 }}>
            <label>Cari teks (ringkasan / pelaku / aksi)</label>
            <input value={cari} onChange={(e) => setCari(e.target.value)} placeholder="Ketik untuk mencari…" />
          </div>
        </div>
        {rows.length === 0 ? <div className="empty">Belum ada catatan audit yang cocok.</div> : (
          <div style={{ overflowX: "auto" }}><table>
            <thead><tr><th>Waktu</th><th>Pelaku</th><th>Aksi</th><th>Entitas</th><th>Ringkasan</th></tr></thead>
            <tbody>{rows.map((r) => (
              <tr key={r.id}>
                <td style={{ whiteSpace: "nowrap" }}>{r.dibuat_pada.replace("T", " ")}</td>
                <td>{r.pengguna_snapshot || "—"}</td>
                <td><b>{r.aksi}</b></td>
                <td>{r.entitas}{r.entitas_id ? ` #${r.entitas_id}` : ""}</td>
                <td>{r.ringkasan}</td>
              </tr>
            ))}</tbody>
          </table></div>
        )}
      </div>
      )}
    </AppShell>
  );
}
