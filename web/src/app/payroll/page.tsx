"use client";
import { useCallback, useEffect, useState } from "react";
import AppShell, { PageHead, ErrorBox } from "@/components/AppShell";
import { api, asList, errMsg, rupiah, type Payroll } from "@/lib/api";

export default function PayrollPage() {
  const now = new Date();
  const [periode, setPeriode] = useState(`${now.getFullYear()}-${String(now.getMonth() + 1).padStart(2, "0")}`);
  const [list, setList] = useState<Payroll[]>([]);
  const [error, setError] = useState("");
  const [notice, setNotice] = useState("");
  const [slip, setSlip] = useState<Payroll | null>(null);

  const load = useCallback(async () => {
    try { setList(asList<Payroll>(await api.get(`/payroll?periode=${encodeURIComponent(periode)}`))); setError(""); }
    catch (e) { setError(errMsg(e)); }
  }, [periode]);
  useEffect(() => { load(); }, [load]);

  async function generate() {
    try { await api.post("/payroll/generate", { periode }); setNotice(`Payroll periode ${periode} dibuat.`); load(); }
    catch (e) { setError(errMsg(e)); }
  }
  async function bayar(id: number) {
    try { await api.put(`/payroll/${id}/status`, { status: "Terbayar" }); setNotice("Payroll ditandai terbayar."); load(); }
    catch (e) { setError(errMsg(e)); }
  }

  const totalBersih = list.reduce((s, p) => s + Number(p.gaji_bersih || 0), 0);

  return (
    <AppShell>
      <PageHead title="Payroll" sub="Penggajian bulanan lengkap dengan BPJS & PPh 21. Slip menampilkan snapshot saat payroll dibuat — tidak berubah walau data karyawan berubah sesudahnya." />
      <ErrorBox error={error} />
      {notice && <div className="notice">✅ {notice}</div>}

      <div className="card">
        <div className="toolbar">
          <div>
            <label>Periode</label>
            <input type="month" value={periode} onChange={(e) => setPeriode(e.target.value)} />
          </div>
          <button className="btn" onClick={generate}>⚙ Generate Payroll</button>
          <div style={{ marginLeft: "auto", fontWeight: 800 }}>Total Gaji Bersih: {rupiah(totalBersih)}</div>
        </div>

        {list.length === 0 ? <div className="empty">Belum ada payroll untuk periode ini. Klik “Generate Payroll”.</div> : (
          <div style={{ overflowX: "auto" }}>
            <table>
              <thead><tr><th>Karyawan</th><th>Divisi</th><th>Gaji Pokok</th><th>Tunjangan</th><th>BPJS Kes.</th><th>BPJS TK</th><th>PPh 21</th><th>Gaji Bersih</th><th>Status</th><th>Aksi</th></tr></thead>
              <tbody>
                {list.map((p) => (
                  <tr key={p.id}>
                    <td><b>{p.karyawan_nama}</b></td><td>{p.divisi}</td>
                    <td>{rupiah(p.gaji_pokok)}</td><td>{rupiah(p.tunjangan)}</td>
                    <td>-{rupiah(p.bpjs_kesehatan)}</td><td>-{rupiah(p.bpjs_ketenagakerjaan)}</td>
                    <td>-{rupiah(p.pph21)}</td><td><b>{rupiah(p.gaji_bersih)}</b></td>
                    <td><span className={`chip ${p.status === "Terbayar" ? "terbayar" : "menunggu"}`}>{p.status}</span></td>
                    <td>
                      <div className="rowflex">
                        <button className="btn small mustard" onClick={() => setSlip(p)}>Slip</button>
                        <button className="btn small olive" disabled={p.status === "Terbayar"} onClick={() => bayar(p.id)}>Tandai Terbayar</button>
                      </div>
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        )}
      </div>

      {slip && (
        <div className="modal-bg" role="dialog" aria-modal="true">
          <div className="modal slip">
            <div style={{ textAlign: "center", borderBottom: "3px double #3B2314", paddingBottom: 10 }}>
              <h2 style={{ margin: 0 }}>KARSA SDM</h2>
              <div>SLIP GAJI KARYAWAN — Periode {slip.periode}</div>
            </div>
            <table style={{ marginTop: 14 }}>
              <tbody>
                <tr><td>Nama Karyawan</td><td><b>{slip.karyawan_nama}</b></td></tr>
                <tr><td>Divisi</td><td>{slip.divisi}</td></tr>
                <tr><td>Jabatan</td><td>{slip.jabatan || "—"}</td></tr>
                <tr><td>Gaji Pokok</td><td>{rupiah(slip.gaji_pokok)}</td></tr>
                <tr><td>Tunjangan</td><td>{rupiah(slip.tunjangan)}</td></tr>
                <tr><td>Potongan BPJS Kesehatan</td><td>-{rupiah(slip.bpjs_kesehatan)}</td></tr>
                <tr><td>Potongan BPJS Ketenagakerjaan</td><td>-{rupiah(slip.bpjs_ketenagakerjaan)}</td></tr>
                <tr><td>Potongan PPh 21</td><td>-{rupiah(slip.pph21)}</td></tr>
                <tr><td><b>Gaji Bersih Diterima</b></td><td><b>{rupiah(slip.gaji_bersih)}</b></td></tr>
                <tr><td>Status Pembayaran</td><td>{slip.status}</td></tr>
              </tbody>
            </table>
            <div className="rowflex no-print" style={{ marginTop: 18 }}>
              <button className="btn" onClick={() => window.print()}>🖨 Cetak Slip</button>
              <button className="btn ghost" onClick={() => setSlip(null)}>Tutup</button>
            </div>
          </div>
        </div>
      )}
    </AppShell>
  );
}
