"use client";
import { useCallback, useEffect, useState } from "react";
import Link from "next/link";
import AppShell, { PageHead, ErrorBox } from "@/components/AppShell";
import { api, asList, downloadWithAuth, errMsg, rupiah, type Payroll } from "@/lib/api";
import { useAuth } from "@/store/auth";

export default function PayrollPage() {
  // Generate & penandaan Terbayar hanya Admin HR (backend menegakkan
  // 403; tombol disembunyikan agar peran lain tidak menekan aksi yang
  // pasti ditolak).
  const peran = useAuth((s) => s.user?.peran);
  const adminHr = peran === "Admin HR";
  const now = new Date();
  const [periode, setPeriode] = useState(`${now.getFullYear()}-${String(now.getMonth() + 1).padStart(2, "0")}`);
  const [list, setList] = useState<Payroll[]>([]);
  const [error, setError] = useState("");
  const [notice, setNotice] = useState("");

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
  async function ekspor(jenis: "ekspor" | "ekspor-pph" | "ekspor-bpjs") {
    const nama = jenis === "ekspor" ? `payroll-register-${periode}.csv` : jenis === "ekspor-pph" ? `payroll-pph21-${periode}.csv` : `payroll-bpjs-${periode}.csv`;
    try { await downloadWithAuth(`/payroll/${jenis}?periode=${encodeURIComponent(periode)}`, nama); setNotice("Berkas CSV diunduh."); }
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
          {adminHr && <button className="btn" onClick={generate}>⚙ Generate Payroll</button>}
          <button className="btn ghost" onClick={() => ekspor("ekspor")}>⬇ Ekspor Register</button>
          <button className="btn ghost" onClick={() => ekspor("ekspor-pph")}>⬇ Ekspor PPh 21</button>
          <button className="btn ghost" onClick={() => ekspor("ekspor-bpjs")}>⬇ Ekspor BPJS</button>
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
                        <Link href={`/payroll/${p.id}`} className="btn small mustard">Slip</Link>
                        {adminHr && <button className="btn small olive" disabled={p.status === "Terbayar"} onClick={() => bayar(p.id)}>Tandai Terbayar</button>}
                      </div>
                    </td>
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
