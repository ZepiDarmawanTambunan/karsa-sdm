"use client";
import { useCallback, useEffect, useState } from "react";
import AppShell, { PageHead, ErrorBox } from "@/components/AppShell";
import { api, asList, errMsg, rupiah, type Karyawan, type Lembur } from "@/lib/api";
import { useAuth } from "@/store/auth";

export default function LemburPage() {
  const user = useAuth((s) => s.user);
  const isKaryawan = (user?.peran || "").toLowerCase().includes("karyawan");
  const [list, setList] = useState<Lembur[]>([]);
  const [karyawan, setKaryawan] = useState<Karyawan[]>([]);
  const [status, setStatus] = useState("");
  const [error, setError] = useState("");
  const [notice, setNotice] = useState("");
  const [showForm, setShowForm] = useState(false);
  const [form, setForm] = useState({ karyawan_id: 0, tanggal: "", jam_mulai: "", jam_selesai: "", jenis: "HARI_KERJA", alasan: "" });

  const load = useCallback(async () => {
    try {
      const q = status ? `?status=${encodeURIComponent(status)}` : "";
      setList(asList<Lembur>(await api.get(`/lembur${q}`)));
      const ks = asList<Karyawan>(await api.get("/karyawan"));
      setKaryawan(ks);
      // Self-service: peran Karyawan selalu mengajukan untuk dirinya.
      setForm((f) => ({ ...f, karyawan_id: isKaryawan && user?.karyawan_id ? user.karyawan_id : (f.karyawan_id || (ks[0]?.id ?? 0)) }));
      setError("");
    } catch (e) { setError(errMsg(e)); }
  }, [status]);
  useEffect(() => { load(); }, [load]);

  async function ajukan(e: React.FormEvent) {
    e.preventDefault();
    try { await api.post("/lembur", form); setNotice("Pengajuan lembur terkirim."); setShowForm(false); load(); }
    catch (err) { setError(errMsg(err)); }
  }
  async function putuskan(l: Lembur, s: "Disetujui" | "Ditolak" | "Dibatalkan") {
    try {
      const body: Record<string, unknown> = { status: s };
      // Untuk lembur hari libur, konfirmasi jam realisasi = total jam tercatat.
      if (s === "Disetujui" && l.jenis === "HARI_LIBUR" && l.total_jam) body.jam_realisasi = l.total_jam;
      await api.put(`/lembur/${l.id}/status`, body);
      setNotice(`Pengajuan lembur ${s === "Disetujui" ? "disetujui" : s === "Ditolak" ? "ditolak" : "dibatalkan"}.`); load();
    } catch (err) { setError(errMsg(err)); }
  }

  const menunggu = (l: Lembur) => (l.status || "").toLowerCase().includes("menunggu") || l.status === "Menunggu";

  return (
    <AppShell>
      <PageHead title="Lembur" sub="Pengajuan, persetujuan berjenjang, dan perhitungan upah lembur sesuai pola hari kerja / hari libur.">
        <button className="btn" onClick={() => setShowForm(!showForm)}>+ Ajukan Lembur</button>
      </PageHead>
      <ErrorBox error={error} />
      {notice && <div className="notice">✅ {notice}</div>}

      {showForm && (
        <div className="card" style={{ marginBottom: 18 }}>
          <h2 style={{ marginTop: 0 }}>Form Pengajuan Lembur</h2>
          <form onSubmit={ajukan}><div className="formgrid">
            <div><label>Karyawan</label><select value={form.karyawan_id} disabled={isKaryawan} onChange={(e) => setForm({ ...form, karyawan_id: Number(e.target.value) })}>{karyawan.filter((k) => !isKaryawan || k.id === user?.karyawan_id).map((k) => <option key={k.id} value={k.id}>{k.nama}{k.status === "Nonaktif" ? " (Nonaktif)" : ""}</option>)}</select></div>
            <div><label>Jenis</label><select value={form.jenis} onChange={(e) => setForm({ ...form, jenis: e.target.value })}><option value="HARI_KERJA">Hari Kerja</option><option value="HARI_LIBUR">Hari Libur</option></select></div>
            <div><label>Tanggal</label><input type="date" required value={form.tanggal} onChange={(e) => setForm({ ...form, tanggal: e.target.value })} /></div>
            <div><label>Jam Mulai</label><input type="time" required value={form.jam_mulai} onChange={(e) => setForm({ ...form, jam_mulai: e.target.value })} /></div>
            <div><label>Jam Selesai</label><input type="time" required value={form.jam_selesai} onChange={(e) => setForm({ ...form, jam_selesai: e.target.value })} /></div>
            <div className="full"><label>Alasan</label><textarea rows={3} value={form.alasan} onChange={(e) => setForm({ ...form, alasan: e.target.value })} /></div>
          </div>
          <div className="rowflex" style={{ marginTop: 14 }}><button className="btn" type="submit">Kirim Pengajuan</button><button className="btn ghost" type="button" onClick={() => setShowForm(false)}>Batal</button></div></form>
        </div>
      )}

      <div className="card">
        <div className="toolbar"><div><label>Filter Status</label>
          <select value={status} onChange={(e) => setStatus(e.target.value)}>
            <option value="">Semua Status</option><option>Menunggu</option><option>Menunggu Atasan</option><option>Menunggu HR</option><option>Disetujui</option><option>Ditolak</option><option>Dibatalkan</option>
          </select></div></div>
        {list.length === 0 ? <div className="empty">Tidak ada pengajuan lembur pada filter ini.</div> : (
          <div style={{ overflowX: "auto" }}><table>
            <thead><tr><th>Karyawan</th><th>Tanggal</th><th>Jam</th><th>Jenis</th><th>Pola</th><th>Total Jam</th><th>Upah / Jam</th><th>Total Upah</th><th>Status</th>{!isKaryawan && <th>Aksi</th>}</tr></thead>
            <tbody>{list.map((l) => (
              <tr key={l.id}>
                <td><b>{l.karyawan_nama}</b><br /><span style={{ fontSize: 12 }}>{l.divisi}</span>{l.peringatan && <div style={{ marginTop: 6 }}><span className="chip terlambat">⚠️ {l.peringatan}</span></div>}</td>
                <td>{l.tanggal}</td><td>{l.jam_mulai}–{l.jam_selesai}</td>
                <td>{l.jenis === "HARI_LIBUR" ? "Hari Libur" : "Hari Kerja"}</td>
                <td>{l.jenis === "HARI_LIBUR" ? (l.pola || "—") : "—"}{l.segmen && l.segmen.length > 0 && <div style={{ fontSize: 12 }}>{l.segmen.map((s, i) => <div key={i}>{s.pengali}× × {s.jam} jam = {rupiah(s.jumlah)}</div>)}</div>}</td>
                <td>{l.total_jam} jam</td><td>{rupiah(l.upah_sejam)}</td><td><b>{rupiah(l.total_upah)}</b></td>
                <td><span className={`chip ${l.status === "Disetujui" ? "disetujui" : l.status === "Ditolak" || l.status === "Dibatalkan" ? "ditolak" : "menunggu"}`}>{l.status_label || l.status}</span>{l.masuk_payroll && <div style={{ marginTop: 6 }}><span className="chip disetujui">Masuk Payroll</span></div>}</td>
                {!isKaryawan && <td><div className="rowflex">
                  <button className="btn small olive" disabled={!menunggu(l)} onClick={() => putuskan(l, "Disetujui")}>Setujui</button>
                  <button className="btn small brick" disabled={!menunggu(l)} onClick={() => putuskan(l, "Ditolak")}>Tolak</button>
                </div></td>}
              </tr>))}</tbody>
          </table></div>
        )}
        {isKaryawan && <p style={{ fontSize: 13 }}>Peran Karyawan hanya dapat melihat & mengajukan lembur; persetujuan dilakukan atasan / Admin HR.</p>}
      </div>
    </AppShell>
  );
}
