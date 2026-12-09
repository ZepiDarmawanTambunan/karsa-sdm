"use client";
import { useCallback, useEffect, useState } from "react";
import AppShell, { PageHead, ErrorBox } from "@/components/AppShell";
import { api, asList, errMsg, rupiah, type JadwalThr, type ThrPenerima } from "@/lib/api";
import { useAuth } from "@/store/auth";

/** THR (Permenaker 6/2016): jadwal per tahun + penerima snapshot.
 *  TERBAYAR -> masuk payroll bulan tanggal bayar sebagai penghasilan
 *  kena pajak. */
export default function ThrPage() {
  const user = useAuth((s) => s.user);
  const canManage = user?.peran === "Admin HR" || user?.peran === "Manajer";
  const [jadwal, setJadwal] = useState<JadwalThr[]>([]);
  const [terpilih, setTerpilih] = useState<number | null>(null);
  const [penerima, setPenerima] = useState<ThrPenerima[]>([]);
  const [form, setForm] = useState({ tahun: new Date().getFullYear(), tanggal_bayar: "", keterangan: "" });
  const [error, setError] = useState("");
  const [notice, setNotice] = useState("");

  const load = useCallback(async () => {
    try {
      const j = asList<JadwalThr>(await api.get("/thr"));
      setJadwal(j);
      setError("");
    } catch (e) { setError(errMsg(e)); }
  }, []);
  useEffect(() => { load(); }, [load]);

  useEffect(() => {
    if (!terpilih) { setPenerima([]); return; }
    api.get(`/thr/${terpilih}/penerima`).then((r) => setPenerima(asList<ThrPenerima>(r))).catch((e) => setError(errMsg(e)));
  }, [terpilih]);

  async function buat(e: React.FormEvent) {
    e.preventDefault();
    try {
      const j = (await api.post("/thr", form)) as JadwalThr;
      setNotice(`Jadwal THR ${j.tahun} dibuat dengan ${j.jumlah_penerima} penerima (total ${rupiah(j.total_nominal)}).`);
      setTerpilih(j.id);
      load();
    } catch (err) { setError(errMsg(err)); }
  }
  async function aksi(id: number, kind: "hitung" | "bayar" | "rencana") {
    try {
      if (kind === "hitung") await api.post(`/thr/${id}/hitung-ulang`, {});
      else await api.put(`/thr/${id}/status`, { status: kind === "bayar" ? "TERBAYAR" : "RENCANA" });
      setNotice(kind === "hitung" ? "Penerima dihitung ulang dari data terbaru." : kind === "bayar" ? "Jadwal ditandai TERBAYAR — THR masuk payroll bulan tanggal bayar." : "Jadwal dikembalikan ke RENCANA.");
      load();
      if (terpilih === id) {
        const r = asList<ThrPenerima>(await api.get(`/thr/${id}/penerima`));
        setPenerima(r);
      }
    } catch (err) { setError(errMsg(err)); }
  }

  const aktif = jadwal.find((j) => j.id === terpilih);

  return (
    <AppShell>
      <PageHead title="THR — Tunjangan Hari Raya" sub="Perhitungan Permenaker 6/2016: masa kerja ≥ 12 bulan = 1× upah sebulan; 1–12 bulan = prorata (masa kerja/12 × upah sebulan). Upah sebulan = gaji pokok + tunjangan tetap tertugaskan." />
      <ErrorBox error={error} />
      {notice && <div className="notice">✅ {notice}</div>}

      {canManage && (
        <div className="card" style={{ marginBottom: 18 }}>
          <h2 style={{ marginTop: 0 }}>Buat Jadwal THR</h2>
          <form onSubmit={buat}>
            <div className="toolbar">
              <div><label>Tahun</label><input type="number" required value={form.tahun} onChange={(e) => setForm({ ...form, tahun: Number(e.target.value) })} /></div>
              <div><label>Tanggal Bayar</label><input type="date" required value={form.tanggal_bayar} onChange={(e) => setForm({ ...form, tanggal_bayar: e.target.value })} /></div>
              <div style={{ flex: 1, minWidth: 220 }}><label>Keterangan</label><input value={form.keterangan} onChange={(e) => setForm({ ...form, keterangan: e.target.value })} placeholder="mis. THR Idul Fitri" /></div>
              <button className="btn" type="submit">Buat & Hitung Penerima</button>
            </div>
          </form>
          <p style={{ fontSize: 13, marginBottom: 0 }}>Penerima & nominal <b>dibekukan sebagai snapshot</b> saat jadwal dibuat. Gunakan "Hitung Ulang" (selama RENCANA) untuk menyegarkan dari data gaji terbaru.</p>
        </div>
      )}

      <div className="card" style={{ marginBottom: 18 }}>
        <h2 style={{ marginTop: 0 }}>Jadwal THR</h2>
        {jadwal.length === 0 ? <div className="empty">Belum ada jadwal THR.</div> : (
          <div style={{ overflowX: "auto" }}>
            <table>
              <thead><tr><th>Tahun</th><th>Tanggal Bayar</th><th>Penerima</th><th>Total</th><th>Status</th><th>Keterangan</th>{canManage && <th>Aksi</th>}</tr></thead>
              <tbody>
                {jadwal.map((j) => (
                  <tr key={j.id} style={terpilih === j.id ? { background: "var(--hatch-widget-surface-muted)" } : undefined}>
                    <td><b>{j.tahun}</b></td><td>{j.tanggal_bayar}</td>
                    <td>{j.jumlah_penerima}</td><td><b>{rupiah(j.total_nominal)}</b></td>
                    <td><span className={`chip ${j.status === "TERBAYAR" ? "disetujui" : "menunggu"}`}>{j.status}</span></td>
                    <td>{j.keterangan || "—"}</td>
                    <td>
                      <div className="rowflex">
                        <button className="btn small" onClick={() => setTerpilih(terpilih === j.id ? null : j.id)}>{terpilih === j.id ? "Tutup" : "Penerima"}</button>
                        {canManage && j.status === "RENCANA" && <button className="btn small mustard" onClick={() => aksi(j.id, "hitung")}>Hitung Ulang</button>}
                        {canManage && j.status === "RENCANA" && <button className="btn small olive" onClick={() => aksi(j.id, "bayar")}>Tandai Terbayar</button>}
                        {canManage && j.status === "TERBAYAR" && <button className="btn small brick" onClick={() => aksi(j.id, "rencana")}>Kembalikan Rencana</button>}
                      </div>
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        )}
      </div>

      {aktif && (
        <div className="card">
          <h2 style={{ marginTop: 0 }}>Penerima THR {aktif.tahun} — total {rupiah(aktif.total_nominal)}</h2>
          <p style={{ fontSize: 13 }}>THR berstatus TERBAYAR masuk ke payroll bulan <b>{aktif.tanggal_bayar.slice(0, 7)}</b> sebagai penghasilan <b>kena pajak</b> (digabung ke bruto bulan pembayaran).</p>
          {penerima.length === 0 ? <div className="empty">Tidak ada penerima.</div> : (
            <div style={{ overflowX: "auto" }}>
              <table>
                <thead><tr><th>Karyawan</th><th>Divisi</th><th>Masa Kerja</th><th>Upah Sebulan</th><th>THR</th><th>Payroll</th></tr></thead>
                <tbody>
                  {penerima.map((p) => (
                    <tr key={p.id}>
                      <td><b>{p.karyawan_nama}</b></td><td>{p.divisi}</td>
                      <td>{p.masa_kerja_bulan} bulan</td><td>{rupiah(p.upah_sebulan)}</td>
                      <td><b>{rupiah(p.nominal)}</b></td>
                      <td>{p.payroll_id ? `Slip #${p.payroll_id}` : "—"}</td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          )}
        </div>
      )}
    </AppShell>
  );
}
