"use client";
import { useCallback, useEffect, useState } from "react";
import AppShell, { PageHead, ErrorBox } from "@/components/AppShell";
import { api, asList, downloadWithAuth, errMsg, rupiah, type RekapPajak } from "@/lib/api";

export default function RekapPajakPage() {
  const [tahun, setTahun] = useState(new Date().getFullYear());
  const [rows, setRows] = useState<RekapPajak[]>([]);
  const [error, setError] = useState("");
  const [notice, setNotice] = useState("");

  const load = useCallback(async () => {
    try { setRows(asList<RekapPajak>(await api.get(`/rekap-pajak?tahun=${tahun}`))); setError(""); }
    catch (e) { setError(errMsg(e)); }
  }, [tahun]);
  useEffect(() => { load(); }, [load]);

  async function ekspor() {
    try { await downloadWithAuth(`/rekap-pajak/ekspor?tahun=${tahun}`, `rekap-pph-${tahun}.csv`); setNotice("Berkas CSV diunduh."); }
    catch (e) { setError(errMsg(e)); }
  }

  return (
    <AppShell>
      <PageHead title="Rekap PPh Tahunan" sub="Rekap internal (format menyerupai 1721-A1) — BUKAN formulir resmi DJP dan tidak terhubung ke e-Bupot. Dihitung dari baris payroll yang tersimpan.">
        <button className="btn ghost" onClick={ekspor}>⬇ Ekspor CSV</button>
      </PageHead>
      <ErrorBox error={error} />
      {notice && <div className="notice">✅ {notice}</div>}
      <div className="card">
        <div className="toolbar">
          <div>
            <label>Tahun</label>
            <input type="number" value={tahun} onChange={(e) => setTahun(Number(e.target.value))} style={{ width: 120 }} />
          </div>
        </div>
        {rows.length === 0 ? <div className="empty">Belum ada baris payroll pada tahun ini.</div> : (
          <div style={{ overflowX: "auto" }}><table>
            <thead><tr><th>Karyawan</th><th>PTKP</th><th>Bulan</th><th>Total Bruto Pajak</th><th>Biaya Jabatan</th><th>Iuran Karyawan</th><th>PPh Terutang</th><th>PPh Dibayar</th><th>Selisih</th><th>Sumber PPh</th></tr></thead>
            <tbody>{rows.map((r) => (
              <tr key={r.karyawan_id}>
                <td><b>{r.karyawan_nama}</b></td><td>{r.status_ptkp || "—"}</td><td>{r.jumlah_bulan}</td>
                <td>{rupiah(r.total_bruto)}</td><td>{rupiah(r.biaya_jabatan)}</td><td>{rupiah(r.iuran_karyawan)}</td>
                <td>{rupiah(r.pph_terutang)}</td><td>{rupiah(r.pph_dibayar)}</td>
                <td><b>{rupiah(r.selisih)}</b></td>
                <td><span className={`chip ${r.sumber_pph === "REKONSILIASI_DESEMBER" ? "disetujui" : "menunggu"}`}>{r.sumber_pph === "REKONSILIASI_DESEMBER" ? "Rekonsiliasi Desember" : "Jumlah Bulanan"}</span></td>
              </tr>
            ))}</tbody>
          </table></div>
        )}
        <p style={{ fontSize: 13 }}>“Rekonsiliasi Desember” berarti PPh terutang dihitung ulang tahunan (Pasal 17) karena tahun itu memiliki baris bulan terakhir resmi; “Jumlah Bulanan” berarti belum ada rekonsiliasi sehingga terutang = jumlah PPh bulanan yang dipotong. Selisih positif = lebih bayar.</p>
      </div>
    </AppShell>
  );
}
