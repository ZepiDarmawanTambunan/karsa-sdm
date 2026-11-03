"use client";
import { useCallback, useEffect, useState } from "react";
import AppShell, { PageHead, ErrorBox } from "@/components/AppShell";
import { api, asList, errMsg, type Absensi, type Karyawan } from "@/lib/api";

function chipClass(status: string) {
  const s = (status || "").toLowerCase();
  if (s.includes("hadir")) return "hadir";
  if (s.includes("terlambat")) return "terlambat";
  if (s.includes("izin") || s.includes("cuti") || s.includes("sakit")) return "izin";
  if (s.includes("alpa")) return "alpa";
  return "default";
}

export default function AbsensiPage() {
  const [list, setList] = useState<Absensi[]>([]);
  const [karyawan, setKaryawan] = useState<Karyawan[]>([]);
  const [selected, setSelected] = useState<number>(0);
  const [error, setError] = useState("");
  const [notice, setNotice] = useState("");

  const load = useCallback(async () => {
    try {
      setList(asList<Absensi>(await api.get("/absensi")));
      const ks = asList<Karyawan>(await api.get("/karyawan"));
      setKaryawan(ks);
      if (ks.length && !selected) setSelected(ks[0].id);
      setError("");
    } catch (e) { setError(errMsg(e)); }
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);
  useEffect(() => { load(); }, [load]);

  async function aksi(kind: "checkin" | "checkout") {
    if (!selected) { setError("Pilih karyawan terlebih dahulu."); return; }
    try {
      await api.post(`/absensi/${kind}`, { karyawan_id: selected });
      setNotice(kind === "checkin" ? "Check-in berhasil dicatat." : "Check-out berhasil dicatat.");
      load();
    } catch (e) { setError(errMsg(e)); }
  }

  // kelompokkan per tanggal untuk tampilan timeline
  const perTanggal = new Map<string, Absensi[]>();
  list.forEach((a) => {
    const arr = perTanggal.get(a.tanggal) || [];
    arr.push(a); perTanggal.set(a.tanggal, arr);
  });

  return (
    <AppShell>
      <PageHead title="Absensi" sub="Rekap kehadiran dan pencatatan masuk / pulang." />
      <ErrorBox error={error} />
      {notice && <div className="notice">✅ {notice}</div>}

      <div className="card" style={{ marginBottom: 18 }}>
        <h2 style={{ marginTop: 0 }}>Catat Kehadiran</h2>
        <div className="toolbar" style={{ marginBottom: 0 }}>
          <div style={{ flex: 1, minWidth: 220 }}>
            <label>Karyawan</label>
            <select value={selected} onChange={(e) => setSelected(Number(e.target.value))}>
              {karyawan.map((k) => <option key={k.id} value={k.id}>{k.nama} — {k.divisi}{k.status === "Nonaktif" ? " (Nonaktif)" : ""}</option>)}
            </select>
          </div>
          <button className="btn olive" onClick={() => aksi("checkin")}>⏰ Check-in</button>
          <button className="btn mustard" onClick={() => aksi("checkout")}>🏁 Check-out</button>
        </div>
      </div>

      <div className="card">
        <h2 style={{ marginTop: 0 }}>Rekap Absensi</h2>
        {list.length === 0 ? <div className="empty">Belum ada catatan absensi.</div> : (
          <div style={{ overflowX: "auto" }}>
            <table>
              <thead><tr><th>Tanggal</th><th>Karyawan</th><th>Divisi</th><th>Jam Masuk</th><th>Jam Keluar</th><th>Status</th><th>Lembur (jam)</th></tr></thead>
              <tbody>
                {list.map((a) => (
                  <tr key={a.id}>
                    <td>{a.tanggal}</td><td><b>{a.karyawan_nama}</b></td><td>{a.divisi}</td>
                    <td>{a.jam_masuk || "—"}</td><td>{a.jam_keluar || "—"}</td>
                    <td><span className={`chip ${chipClass(a.status)}`}>{a.status}</span></td>
                    <td>{a.lembur_jam ?? 0}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        )}

        {perTanggal.size > 0 && (
          <>
            <h3 style={{ marginTop: 26 }}>Linimasa per Hari</h3>
            {[...perTanggal.entries()].map(([tgl, items]) => (
              <div key={tgl} style={{ marginBottom: 10 }}>
                <b>📅 {tgl}</b>
                <div className="rowflex" style={{ marginTop: 5 }}>
                  {items.map((a) => (
                    <span key={a.id} className={`chip ${chipClass(a.status)}`}>{a.karyawan_nama}: {a.status}</span>
                  ))}
                </div>
              </div>
            ))}
          </>
        )}
      </div>
    </AppShell>
  );
}
