"use client";
import { Fragment, useCallback, useEffect, useState } from "react";
import AppShell, { PageHead, ErrorBox } from "@/components/AppShell";
import { api, asList, downloadWithAuth, errMsg, type RekapPeriodeItem } from "@/lib/api";

/** Format durasi menit konsisten: "1 jam 5 menit" / "45 menit" / "2 jam". */
function formatMenit(menit: number): string {
  const jam = Math.floor(menit / 60);
  const sisa = menit % 60;
  if (jam > 0 && sisa > 0) return `${jam} jam ${sisa} menit`;
  if (jam > 0) return `${jam} jam`;
  return `${sisa} menit`;
}

function awalBulanIni(): string {
  const d = new Date();
  return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-01`;
}
function hariIni(): string {
  const d = new Date();
  return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;
}

export default function RekapAbsensiPage() {
  const [dari, setDari] = useState(awalBulanIni());
  const [sampai, setSampai] = useState(hariIni());
  const [rows, setRows] = useState<RekapPeriodeItem[]>([]);
  const [error, setError] = useState("");
  const [terbuka, setTerbuka] = useState<Record<number, boolean>>({});

  const load = useCallback(async () => {
    try {
      setRows(asList<RekapPeriodeItem>(await api.get(`/absensi/rekap-periode?dari=${dari}&sampai=${sampai}`)));
      setError("");
    } catch (e) { setError(errMsg(e)); }
  }, [dari, sampai]);
  useEffect(() => { load(); }, [load]);

  const totalTelat = rows.reduce((a, r) => a + r.jumlah_terlambat, 0);
  const totalMenit = rows.reduce((a, r) => a + r.total_menit_terlambat, 0);
  const totalAlpa = rows.reduce((a, r) => a + r.jumlah_alpa, 0);

  return (
    <AppShell>
      <PageHead title="Rekap Absensi" sub="Rekap keterlambatan & ketidakhadiran per karyawan dalam satu periode. Menit terlambat dihitung dari jam masuk aktual terhadap jam mulai jadwal + toleransi yang tersimpan pada baris absensi.">
        <button className="btn" onClick={() => downloadWithAuth(`/absensi/rekap-periode/ekspor?dari=${dari}&sampai=${sampai}`, `rekap-absensi-${dari}-${sampai}.csv`).catch((err) => setError(errMsg(err)))}>⬇ Ekspor CSV</button>
      </PageHead>
      <ErrorBox error={error} />

      <div className="card">
        <div className="toolbar">
          <div><label>Dari Tanggal</label><input type="date" value={dari} onChange={(e) => setDari(e.target.value)} /></div>
          <div><label>Sampai Tanggal</label><input type="date" value={sampai} onChange={(e) => setSampai(e.target.value)} /></div>
          <div style={{ fontWeight: 800 }}>{rows.length} karyawan • Telat {totalTelat}× ({formatMenit(totalMenit)}) • Alpa {totalAlpa}×</div>
        </div>
        {rows.length === 0 ? <div className="empty">Tidak ada catatan absensi pada periode ini.</div> : (
          <div style={{ overflowX: "auto" }}><table>
            <thead><tr><th></th><th>Karyawan</th><th>Divisi</th><th>Hadir</th><th>Terlambat</th><th>Total Telat</th><th>Alpa</th><th>Izin</th><th>Dinas</th><th>Hari Tercatat</th></tr></thead>
            <tbody>{rows.map((r) => (
              <Fragment key={r.karyawan_id}>
                <tr>
                  <td><button className="btn small ghost" aria-label="Perluas rincian" onClick={() => setTerbuka((m) => ({ ...m, [r.karyawan_id]: !m[r.karyawan_id] }))}>{terbuka[r.karyawan_id] ? "▾" : "▸"}</button></td>
                  <td><b>{r.nama}</b></td><td>{r.divisi}</td>
                  <td>{r.jumlah_hadir}</td>
                  <td>{r.jumlah_terlambat > 0 ? <span className="chip terlambat">Telat ×{r.jumlah_terlambat}</span> : "—"}</td>
                  <td><b>{r.total_menit_terlambat > 0 ? formatMenit(r.total_menit_terlambat) : "—"}</b></td>
                  <td>{r.jumlah_alpa > 0 ? <span className="chip ditolak">Alpa ×{r.jumlah_alpa}</span> : "—"}</td>
                  <td>{r.jumlah_izin}</td><td>{r.jumlah_dinas}</td><td>{r.jumlah_hari_tercatat}</td>
                </tr>
                {terbuka[r.karyawan_id] && (
                  <tr><td></td><td colSpan={9} style={{ fontSize: 13 }}>
                    {r.terlambat_rincian.length > 0 && <div><b>Tanggal terlambat:</b> {r.terlambat_rincian.map((t) => `${t.tanggal} (${formatMenit(t.menit)})`).join(" • ")}</div>}
                    {r.tanggal_alpa.length > 0 && <div><b>Tanggal alpa:</b> {r.tanggal_alpa.join(" • ")}</div>}
                    {r.terlambat_rincian.length === 0 && r.tanggal_alpa.length === 0 && <div>Tidak ada keterlambatan / alpa pada periode ini.</div>}
                  </td></tr>
                )}
              </Fragment>))}</tbody>
          </table></div>
        )}
      </div>
    </AppShell>
  );
}
