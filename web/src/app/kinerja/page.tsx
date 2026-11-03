"use client";
import { useCallback, useEffect, useState } from "react";
import AppShell, { PageHead, ErrorBox } from "@/components/AppShell";
import { api, asList, errMsg, type Karyawan, type Kinerja, type RingkasanTim } from "@/lib/api";

export default function KinerjaPage() {
  const [list, setList] = useState<Kinerja[]>([]);
  const [ringkasan, setRingkasan] = useState<RingkasanTim[]>([]);
  const [karyawan, setKaryawan] = useState<Karyawan[]>([]);
  const [error, setError] = useState("");
  const [notice, setNotice] = useState("");
  const [form, setForm] = useState({ karyawan_id: 0, periode: "", skor: 80, catatan: "" });
  const [showForm, setShowForm] = useState(false);

  const load = useCallback(async () => {
    try {
      setList(asList<Kinerja>(await api.get("/kinerja")));
      setRingkasan(asList<RingkasanTim>(await api.get("/kinerja/ringkasan-tim")));
      const ks = asList<Karyawan>(await api.get("/karyawan"));
      setKaryawan(ks);
      setForm((f) => ({ ...f, karyawan_id: f.karyawan_id || (ks[0]?.id ?? 0) }));
      setError("");
    } catch (e) { setError(errMsg(e)); }
  }, []);
  useEffect(() => { load(); }, [load]);

  async function tambah(e: React.FormEvent) {
    e.preventDefault();
    try {
      await api.post("/kinerja", { ...form, skor: Number(form.skor) });
      setNotice("Penilaian kinerja ditambahkan."); setShowForm(false); load();
    } catch (err) { setError(errMsg(err)); }
  }

  return (
    <AppShell>
      <PageHead title="Kinerja" sub="Penilaian karyawan dan rata-rata skor per tim.">
        <button className="btn" onClick={() => setShowForm(!showForm)}>+ Tambah Penilaian</button>
      </PageHead>
      <ErrorBox error={error} />
      {notice && <div className="notice">✅ {notice}</div>}

      {ringkasan.length > 0 && (
        <div className="grid stats" style={{ marginBottom: 18 }}>
          {ringkasan.map((r) => (
            <div className="card stat" key={r.divisi}>
              <div className="ico">🏆</div>
              <div className="num">{Number(r.rata_rata || 0).toFixed(1)}</div>
              <div className="lbl">{r.divisi} • {r.jumlah} penilaian</div>
            </div>
          ))}
        </div>
      )}

      {showForm && (
        <div className="card" style={{ marginBottom: 18 }}>
          <h2 style={{ marginTop: 0 }}>Tambah Penilaian Kinerja</h2>
          <form onSubmit={tambah}>
            <div className="formgrid">
              <div><label>Karyawan</label>
                <select value={form.karyawan_id} onChange={(e) => setForm({ ...form, karyawan_id: Number(e.target.value) })}>
                  {karyawan.map((k) => <option key={k.id} value={k.id}>{k.nama} — {k.divisi}</option>)}
                </select>
              </div>
              <div><label>Periode</label><input required placeholder="mis. 2026-Q4 atau 2026-11" value={form.periode} onChange={(e) => setForm({ ...form, periode: e.target.value })} /></div>
              <div><label>Skor (0–100)</label><input type="number" min={0} max={100} required value={form.skor} onChange={(e) => setForm({ ...form, skor: Number(e.target.value) })} /></div>
              <div><label>Catatan</label><input value={form.catatan} onChange={(e) => setForm({ ...form, catatan: e.target.value })} /></div>
            </div>
            <div className="rowflex" style={{ marginTop: 14 }}>
              <button className="btn" type="submit">Simpan Penilaian</button>
              <button className="btn ghost" type="button" onClick={() => setShowForm(false)}>Batal</button>
            </div>
          </form>
        </div>
      )}

      <div className="card">
        <h2 style={{ marginTop: 0 }}>Daftar Penilaian</h2>
        {list.length === 0 ? <div className="empty">Belum ada penilaian kinerja.</div> : (
          <div style={{ overflowX: "auto" }}>
            <table>
              <thead><tr><th>Karyawan</th><th>Divisi</th><th>Periode</th><th>Skor</th><th>Visual</th><th>Catatan</th></tr></thead>
              <tbody>
                {list.map((k) => (
                  <tr key={k.id}>
                    <td><b>{k.karyawan_nama || `#${k.karyawan_id}`}</b></td><td>{k.divisi || "—"}</td>
                    <td>{k.periode}</td><td><b>{k.skor}</b></td>
                    <td style={{ minWidth: 140 }}><div className="progress"><i style={{ width: `${Math.min(100, Math.max(0, k.skor))}%` }} /></div></td>
                    <td>{k.catatan}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        )}
      </div>
    </AppShell>
  );
}
