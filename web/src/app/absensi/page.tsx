"use client";
import { useCallback, useEffect, useState } from "react";
import AppShell, { PageHead, ErrorBox } from "@/components/AppShell";
import { api, asList, errMsg, type Absensi, type JamKerja, type Karyawan, type Roster } from "@/lib/api";
import { useAuth } from "@/store/auth";

function chipClass(status: string) {
  const s = (status || "").toLowerCase();
  if (s.includes("hadir")) return "hadir";
  if (s.includes("terlambat")) return "terlambat";
  if (s.includes("dinas")) return "dinas";
  if (s.includes("izin") || s.includes("cuti") || s.includes("sakit")) return "izin";
  if (s.includes("alpa")) return "alpa";
  return "default";
}

const HARI = ["", "Sen", "Sel", "Rab", "Kam", "Jum", "Sab", "Min"];
function labelHari(hk: string | null): string {
  if (!hk) return "—";
  return hk.split(",").map((d) => HARI[Number(d)] || d).join(", ");
}
const POLA_KOSONG: Partial<JamKerja> = {
  nama: "", tipe: "SHIFT", jam_masuk: "09:00", jam_keluar: "17:00",
  lintas_hari: false, toleransi_menit: 0, hari_kerja: "1,2,3,4,5", aktif: true,
};

export default function AbsensiPage() {
  const user = useAuth((s) => s.user);
  const canManage = user?.peran === "Admin HR" || user?.peran === "Manajer";
  const [list, setList] = useState<Absensi[]>([]);
  const [karyawan, setKaryawan] = useState<Karyawan[]>([]);
  const [selected, setSelected] = useState<number>(0);
  const [error, setError] = useState("");
  const [notice, setNotice] = useState("");
  // Jam kerja & roster (fixed + shift)
  const [pola, setPola] = useState<JamKerja[]>([]);
  const [roster, setRoster] = useState<Roster[]>([]);
  const [polaForm, setPolaForm] = useState<Partial<JamKerja> | null>(null);
  const [rosterForm, setRosterForm] = useState<{ karyawan_id: number; tanggal: string; jam_kerja_id: number }>({ karyawan_id: 0, tanggal: "", jam_kerja_id: 0 });

  const load = useCallback(async () => {
    try {
      setList(asList<Absensi>(await api.get("/absensi")));
      const ks = asList<Karyawan>(await api.get("/karyawan"));
      setKaryawan(ks);
      if (ks.length && !selected) setSelected(ks[0].id);
      setPola(asList<JamKerja>(await api.get("/jam-kerja")));
      setRoster(asList<Roster>(await api.get("/roster")));
      setError("");
    } catch (e) { setError(errMsg(e)); }
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);
  useEffect(() => { load(); }, [load]);

  async function simpanPola(e: React.FormEvent) {
    e.preventDefault();
    if (!polaForm) return;
    if (!(polaForm.nama || "").trim()) { setError("Nama pola wajib diisi."); return; }
    if (polaForm.jam_masuk === polaForm.jam_keluar) { setError("Jam masuk dan jam keluar tidak boleh sama."); return; }
    const payload = {
      nama: polaForm.nama, tipe: polaForm.tipe,
      jam_masuk: polaForm.jam_masuk, jam_keluar: polaForm.jam_keluar,
      lintas_hari: polaForm.tipe === "SHIFT" ? !!polaForm.lintas_hari : false,
      toleransi_menit: Number(polaForm.toleransi_menit || 0),
      hari_kerja: polaForm.tipe === "TETAP" ? (polaForm.hari_kerja || "1,2,3,4,5") : null,
    };
    try {
      if (polaForm.id) { await api.put(`/jam-kerja/${polaForm.id}`, payload); setNotice(`Pola "${polaForm.nama}" diperbarui. Riwayat absensi lama tidak berubah (memakai snapshot).`); }
      else { await api.post("/jam-kerja", payload); setNotice(`Pola "${polaForm.nama}" dibuat.`); }
      setPolaForm(null); load();
    } catch (err) { setError(errMsg(err)); }
  }

  async function ubahAktifPola(p: JamKerja, aktif: boolean) {
    if (!aktif) {
      const ok = window.confirm(
        `Nonaktifkan pola "${p.nama}"?\n\nPola TIDAK dihapus: pola tidak bisa dipasang ke roster baru, ` +
        `tetapi roster lama tetap dihormati dan riwayat absensi yang memakai snapshot pola ini tidak berubah.`);
      if (!ok) return;
    }
    try {
      await api.put(`/jam-kerja/${p.id}/status`, { aktif });
      setNotice(aktif ? `Pola "${p.nama}" diaktifkan kembali.` : `Pola "${p.nama}" dinonaktifkan.`);
      load();
    } catch (err) { setError(errMsg(err)); }
  }

  async function pasangRoster(e: React.FormEvent) {
    e.preventDefault();
    if (!rosterForm.karyawan_id || !rosterForm.tanggal || !rosterForm.jam_kerja_id) {
      setError("Pilih karyawan, tanggal, dan shift untuk memasang roster."); return;
    }
    try {
      const r = await api.post<Roster>("/roster", rosterForm);
      setNotice(`Roster ${r.karyawan_nama} pada ${r.tanggal} = ${r.jam_kerja_nama} (bila tanggal itu sudah ada jadwal, shift-nya diganti).`);
      load();
    } catch (err) { setError(errMsg(err)); }
  }

  async function hapusRoster(r: Roster) {
    const ok = window.confirm(`Hapus roster ${r.karyawan_nama} pada ${r.tanggal} (${r.jam_kerja_nama})?\n\nRoster adalah jadwal ke depan dan boleh dihapus; riwayat absensi yang sudah tercatat tidak terpengaruh.`);
    if (!ok) return;
    try { await api.requestDelete(`/roster/${r.id}`); setNotice("Roster terhapus."); load(); }
    catch (err) { setError(errMsg(err)); }
  }

  async function aksi(kind: "checkin" | "checkout") {
    if (!selected) { setError("Pilih karyawan terlebih dahulu."); return; }
    // Check-in: coba ambil geolocation perangkat (maks 3 detik).
    // Izin ditolak / tidak tersedia TIDAK menghalangi check-in —
    // backend menandainya TANPA_LOKASI. Server sendiri yang
    // memutuskan fitur lokasi aktif (parameter kantor.*).
    let coords: { lat: number; long: number } | null = null;
    if (kind === "checkin" && typeof navigator !== "undefined" && navigator.geolocation) {
      coords = await new Promise((resolve) => {
        const timer = setTimeout(() => resolve(null), 3000);
        navigator.geolocation.getCurrentPosition(
          (pos) => { clearTimeout(timer); resolve({ lat: pos.coords.latitude, long: pos.coords.longitude }); },
          () => { clearTimeout(timer); resolve(null); },
          { timeout: 2800, maximumAge: 60000 },
        );
      });
    }
    try {
      await api.post(`/absensi/${kind}`, { karyawan_id: selected, ...(coords ? { lat: coords.lat, long: coords.long } : {}) });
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

      <div className="card" style={{ marginBottom: 18 }}>
        <div className="pagehead" style={{ marginBottom: 8 }}>
          <div>
            <h2 style={{ margin: 0 }}>Jam Kerja — Tetap &amp; Shift</h2>
            <p style={{ margin: "4px 0 0", fontSize: 14 }}>
              Check-in mengikuti jadwal yang berlaku: <b>roster shift mengalahkan pola tetap</b>.
              Terlambat dihitung dari jam masuk jadwal + toleransi. Di luar hari kerja pola tetap, kehadiran tetap dicatat dan diberi keterangan.
              Setiap catatan absensi menyimpan <b>snapshot jadwalnya</b>, jadi perubahan pola tidak mengubah riwayat.
            </p>
          </div>
          {canManage && <button className="btn" onClick={() => setPolaForm({ ...POLA_KOSONG })}>+ Pola Baru</button>}
        </div>

        {pola.length === 0 ? <div className="empty">Belum ada pola jam kerja.</div> : (
          <div style={{ overflowX: "auto" }}>
            <table>
              <thead><tr><th>Nama Pola</th><th>Tipe</th><th>Jam Masuk</th><th>Jam Keluar</th><th>Lintas Hari</th><th>Toleransi</th><th>Hari Kerja</th><th>Status</th>{canManage && <th>Aksi</th>}</tr></thead>
              <tbody>
                {pola.map((p) => (
                  <tr key={p.id}>
                    <td><b>{p.nama}</b></td>
                    <td>{p.tipe === "TETAP" ? "Tetap (fixed)" : "Shift"}</td>
                    <td>{p.jam_masuk}</td><td>{p.jam_keluar}</td>
                    <td>{p.lintas_hari ? "Ya" : "Tidak"}</td>
                    <td>{p.toleransi_menit} mnt</td>
                    <td>{p.tipe === "TETAP" ? labelHari(p.hari_kerja) : "—"}</td>
                    <td><span className={`chip ${p.aktif ? "aktif" : "nonaktif"}`}>{p.aktif ? "Aktif" : "Nonaktif"}</span></td>
                    {canManage && (
                      <td>
                        <div className="rowflex">
                          <button className="btn small mustard" onClick={() => setPolaForm({ ...p })}>Edit</button>
                          {p.aktif
                            ? <button className="btn small brick" onClick={() => ubahAktifPola(p, false)}>Nonaktifkan</button>
                            : <button className="btn small olive" onClick={() => ubahAktifPola(p, true)}>Aktifkan</button>}
                        </div>
                      </td>
                    )}
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        )}
        {!canManage && <p style={{ fontSize: 13 }}>Mengatur pola jam kerja &amp; roster hanya dapat dilakukan Admin HR atau Manajer.</p>}

        <h3 style={{ marginTop: 24 }}>Roster Shift</h3>
        {canManage && (
          <form onSubmit={pasangRoster}>
            <div className="toolbar">
              <div style={{ flex: 1, minWidth: 200 }}>
                <label>Karyawan</label>
                <select value={rosterForm.karyawan_id || ""} onChange={(e) => setRosterForm({ ...rosterForm, karyawan_id: Number(e.target.value) })}>
                  <option value="">— pilih karyawan —</option>
                  {karyawan.filter((k) => k.status !== "Nonaktif").map((k) => <option key={k.id} value={k.id}>{k.nama} — {k.divisi}</option>)}
                </select>
              </div>
              <div>
                <label>Tanggal</label>
                <input type="date" value={rosterForm.tanggal} onChange={(e) => setRosterForm({ ...rosterForm, tanggal: e.target.value })} />
              </div>
              <div>
                <label>Shift (aktif)</label>
                <select value={rosterForm.jam_kerja_id || ""} onChange={(e) => setRosterForm({ ...rosterForm, jam_kerja_id: Number(e.target.value) })}>
                  <option value="">— pilih shift —</option>
                  {pola.filter((p) => p.tipe === "SHIFT" && p.aktif).map((p) => <option key={p.id} value={p.id}>{p.nama} ({p.jam_masuk}–{p.jam_keluar})</option>)}
                </select>
              </div>
              <button className="btn olive" type="submit">Pasang Roster</button>
            </div>
          </form>
        )}
        {roster.length === 0 ? <div className="empty">Belum ada roster. Karyawan tanpa roster mengikuti pola tetap.</div> : (
          <div style={{ overflowX: "auto" }}>
            <table>
              <thead><tr><th>Tanggal</th><th>Karyawan</th><th>Shift</th>{canManage && <th>Aksi</th>}</tr></thead>
              <tbody>
                {roster.map((r) => (
                  <tr key={r.id}>
                    <td>{r.tanggal}</td><td><b>{r.karyawan_nama}</b></td><td>{r.jam_kerja_nama}</td>
                    {canManage && <td><button className="btn small brick" onClick={() => hapusRoster(r)}>Hapus Jadwal</button></td>}
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        )}
      </div>

      {polaForm && (
        <div className="modal-bg" role="dialog" aria-modal="true">
          <div className="modal">
            <h2 style={{ marginTop: 0 }}>{polaForm.id ? "Edit Pola Jam Kerja" : "Pola Jam Kerja Baru"}</h2>
            <form onSubmit={simpanPola}>
              <div className="formgrid">
                <div className="full"><label>Nama Pola</label><input required value={polaForm.nama || ""} onChange={(e) => setPolaForm({ ...polaForm, nama: e.target.value })} placeholder="cth. Shift Senja" /></div>
                <div><label>Tipe</label>
                  <select value={polaForm.tipe || "SHIFT"} onChange={(e) => setPolaForm({ ...polaForm, tipe: e.target.value })}>
                    <option value="TETAP">TETAP — pola perusahaan (fixed)</option>
                    <option value="SHIFT">SHIFT — dipasang lewat roster</option>
                  </select>
                </div>
                <div><label>Toleransi Terlambat (menit)</label>
                  <input type="number" min={0} max={120} value={polaForm.toleransi_menit ?? 0} onChange={(e) => setPolaForm({ ...polaForm, toleransi_menit: Number(e.target.value) })} />
                </div>
                <div><label>Jam Masuk</label><input type="time" required value={polaForm.jam_masuk || ""} onChange={(e) => setPolaForm({ ...polaForm, jam_masuk: e.target.value })} /></div>
                <div><label>Jam Keluar</label><input type="time" required value={polaForm.jam_keluar || ""} onChange={(e) => setPolaForm({ ...polaForm, jam_keluar: e.target.value })} /></div>
                {polaForm.tipe === "SHIFT" && (
                  <div className="full">
                    <label>
                      <input type="checkbox" checked={!!polaForm.lintas_hari} onChange={(e) => setPolaForm({ ...polaForm, lintas_hari: e.target.checked })} style={{ width: "auto", marginRight: 8 }} />
                      Lintas hari (shift malam menyeberang tengah malam, cth. 23:00–07:00)
                    </label>
                  </div>
                )}
                {polaForm.tipe === "TETAP" && (
                  <div className="full"><label>Hari Kerja (1=Senin … 7=Minggu, pisah koma)</label>
                    <input value={polaForm.hari_kerja || ""} onChange={(e) => setPolaForm({ ...polaForm, hari_kerja: e.target.value })} placeholder="1,2,3,4,5" />
                  </div>
                )}
              </div>
              <div className="rowflex" style={{ marginTop: 16 }}>
                <button className="btn" type="submit">Simpan</button>
                <button className="btn ghost" type="button" onClick={() => setPolaForm(null)}>Batal</button>
              </div>
            </form>
          </div>
        </div>
      )}

      <div className="card">
        <h2 style={{ marginTop: 0 }}>Rekap Absensi</h2>
        {list.length === 0 ? <div className="empty">Belum ada catatan absensi.</div> : (
          <div style={{ overflowX: "auto" }}>
            <table>
              <thead><tr><th>Tanggal</th><th>Karyawan</th><th>Divisi</th><th>Jam Masuk</th><th>Jam Keluar</th><th>Status</th><th>Jadwal (snapshot)</th><th>Lembur (jam)</th><th>Lokasi</th><th>Keterangan</th></tr></thead>
              <tbody>
                {list.map((a) => (
                  <tr key={a.id}>
                    <td>{a.tanggal}</td><td><b>{a.karyawan_nama}</b></td><td>{a.divisi}</td>
                    <td>{a.jam_masuk || "—"}</td><td>{a.jam_keluar || "—"}</td>
                    <td><span className={`chip ${chipClass(a.status)}`}>{a.status}</span></td>
                    <td>{a.jadwal_nama ? `${a.jadwal_nama} (${a.jadwal_masuk || "—"}–${a.jadwal_keluar || "—"})` : "—"}</td>
                    <td>{a.lembur_jam ?? 0}</td>
                    <td>{a.penanda_lokasi ? <span className={`chip ${a.penanda_lokasi === "DALAM_RADIUS" ? "disetujui" : a.penanda_lokasi === "LUAR_RADIUS" ? "ditolak" : "menunggu"}`}>{a.penanda_lokasi === "DALAM_RADIUS" ? "📍 Dalam Radius" : a.penanda_lokasi === "LUAR_RADIUS" ? "📍 Luar Radius" : "📍 Tanpa Lokasi"}{a.jarak_meter != null ? ` (${Math.round(a.jarak_meter)} m)` : ""}</span> : "—"}</td>
                    <td>{a.keterangan || "—"}</td>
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
