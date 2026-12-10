"use client";
import { useCallback, useEffect, useState } from "react";
import AppShell, { PageHead, ErrorBox } from "@/components/AppShell";
import { api, asList, errMsg, rupiah, type Karyawan, type Lembur, type ParameterItem, type PerintahLembur } from "@/lib/api";
import { useAuth } from "@/store/auth";

export default function LemburPage() {
  const user = useAuth((s) => s.user);
  const isKaryawan = (user?.peran || "").toLowerCase().includes("karyawan");
  const bisaPerintah = user?.peran === "Admin HR" || user?.peran === "Manajer";
  const [list, setList] = useState<Lembur[]>([]);
  const [karyawan, setKaryawan] = useState<Karyawan[]>([]);
  const [status, setStatus] = useState("");
  const [error, setError] = useState("");
  const [notice, setNotice] = useState("");
  const [showForm, setShowForm] = useState(false);
  const [form, setForm] = useState({ karyawan_id: 0, tanggal: "", jam_mulai: "", jam_selesai: "", jenis: "HARI_KERJA", alasan: "", perintah_id: 0, realisasi_mulai: "", realisasi_selesai: "" });
  // Aturan lembur (migrasi 024): perintah (SPL) + mode kebijakan.
  const [perintah, setPerintah] = useState<PerintahLembur[]>([]);
  const [mode, setMode] = useState("PENGAJUAN");
  const [showPerintahForm, setShowPerintahForm] = useState(false);
  const [pform, setPform] = useState({ karyawan_id: 0, tanggal: "", jam_mulai: "", jam_selesai: "", tugas: "" });
  const [realisasiForm, setRealisasiForm] = useState<Record<number, { mulai: string; selesai: string }>>({});

  const load = useCallback(async () => {
    try {
      const q = status ? `?status=${encodeURIComponent(status)}` : "";
      setList(asList<Lembur>(await api.get(`/lembur${q}`)));
      const ks = asList<Karyawan>(await api.get("/karyawan"));
      setKaryawan(ks);
      setPerintah(asList<PerintahLembur>(await api.get("/perintah-lembur")));
      // Mode kebijakan dari parameter (hanya terbaca Admin HR;
      // peran lain memakai perilaku server sebagai penentu).
      try {
        const params = asList<ParameterItem>(await api.get("/parameter"));
        const m = params.find((p) => p.kunci === "lembur.mode");
        if (m) setMode(m.nilai);
      } catch { /* abaikan: server tetap menegakkan mode */ }
      // Self-service: peran Karyawan selalu mengajukan untuk dirinya.
      setForm((f) => ({ ...f, karyawan_id: isKaryawan && user?.karyawan_id ? user.karyawan_id : (f.karyawan_id || (ks[0]?.id ?? 0)) }));
      setPform((f) => ({ ...f, karyawan_id: f.karyawan_id || (ks[0]?.id ?? 0) }));
      setError("");
    } catch (e) { setError(errMsg(e)); }
  }, [status]);
  useEffect(() => { load(); }, [load]);

  async function ajukan(e: React.FormEvent) {
    e.preventDefault();
    try {
      const body: Record<string, unknown> = { ...form };
      if (!form.perintah_id) delete body.perintah_id; else body.perintah_id = form.perintah_id;
      if (!form.realisasi_mulai || !form.realisasi_selesai) { delete body.realisasi_mulai; delete body.realisasi_selesai; }
      await api.post("/lembur", body); setNotice("Pengajuan lembur terkirim."); setShowForm(false); load();
    }
    catch (err) { setError(errMsg(err)); }
  }
  async function buatPerintah(e: React.FormEvent) {
    e.preventDefault();
    try { await api.post("/perintah-lembur", pform); setNotice("Perintah lembur (SPL) dibuat."); setShowPerintahForm(false); load(); }
    catch (err) { setError(errMsg(err)); }
  }
  async function batalkanPerintah(p: PerintahLembur) {
    if (!window.confirm(`Batalkan perintah lembur untuk ${p.karyawan_nama} (${p.tanggal})?`)) return;
    try { await api.put(`/perintah-lembur/${p.id}/status`, { status: "Dibatalkan" }); setNotice("Perintah lembur dibatalkan."); load(); }
    catch (err) { setError(errMsg(err)); }
  }
  async function simpanRealisasi(l: Lembur) {
    const f = realisasiForm[l.id];
    if (!f?.mulai || !f?.selesai) { setError("Isi jam realisasi mulai & selesai terlebih dahulu."); return; }
    try {
      await api.put(`/lembur/${l.id}/realisasi`, { realisasi_mulai: f.mulai, realisasi_selesai: f.selesai });
      setNotice("Realisasi lembur tersimpan; durasi dibayar dihitung ulang."); load();
    } catch (err) { setError(errMsg(err)); }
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
            <div><label>Perintah Lembur (SPL){mode === "PERINTAH" ? " — wajib di mode PERINTAH" : mode === "HIBRIDA" ? " — opsional di mode HIBRIDA" : ""}</label>
              <select value={form.perintah_id} required={mode === "PERINTAH"} onChange={(e) => setForm({ ...form, perintah_id: Number(e.target.value) })}>
                <option value={0}>— Tanpa perintah —</option>
                {perintah.filter((p) => p.status === "AKTIF" && p.karyawan_id === form.karyawan_id && (!form.tanggal || p.tanggal === form.tanggal)).map((p) => <option key={p.id} value={p.id}>{p.tanggal} • {p.jam_mulai_rencana}–{p.jam_selesai_rencana} • {p.tugas}</option>)}
              </select></div>
            <div><label>Realisasi Mulai (opsional)</label><input type="time" value={form.realisasi_mulai} onChange={(e) => setForm({ ...form, realisasi_mulai: e.target.value })} /></div>
            <div><label>Realisasi Selesai (opsional)</label><input type="time" value={form.realisasi_selesai} onChange={(e) => setForm({ ...form, realisasi_selesai: e.target.value })} /></div>
            <div className="full"><label>Alasan</label><textarea rows={3} value={form.alasan} onChange={(e) => setForm({ ...form, alasan: e.target.value })} /></div>
          </div>
          <div className="rowflex" style={{ marginTop: 14 }}><button className="btn" type="submit">Kirim Pengajuan</button><button className="btn ghost" type="button" onClick={() => setShowForm(false)}>Batal</button></div></form>
        </div>
      )}

      <div className="card" style={{ marginBottom: 18 }}>
        <div className="toolbar"><div><h2 style={{ margin: 0 }}>Perintah Lembur (SPL)</h2>
          <p style={{ fontSize: 13, margin: "4px 0 0" }}>Mode kebijakan saat ini: <b>{mode}</b>{mode === "PERINTAH" ? " — pengajuan wajib menautkan perintah aktif." : mode === "HIBRIDA" ? " — perintah opsional." : " — pengajuan karyawan tanpa perintah."}</p></div>
          {bisaPerintah && <button className="btn" onClick={() => setShowPerintahForm(!showPerintahForm)}>+ Buat Perintah</button>}</div>
        {showPerintahForm && bisaPerintah && (
          <form onSubmit={buatPerintah}><div className="formgrid">
            <div><label>Karyawan</label><select value={pform.karyawan_id} onChange={(e) => setPform({ ...pform, karyawan_id: Number(e.target.value) })}>{karyawan.map((k) => <option key={k.id} value={k.id}>{k.nama}{k.status === "Nonaktif" ? " (Nonaktif)" : ""}</option>)}</select></div>
            <div><label>Tanggal</label><input type="date" required value={pform.tanggal} onChange={(e) => setPform({ ...pform, tanggal: e.target.value })} /></div>
            <div><label>Jam Mulai Rencana</label><input type="time" required value={pform.jam_mulai} onChange={(e) => setPform({ ...pform, jam_mulai: e.target.value })} /></div>
            <div><label>Jam Selesai Rencana</label><input type="time" required value={pform.jam_selesai} onChange={(e) => setPform({ ...pform, jam_selesai: e.target.value })} /></div>
            <div className="full"><label>Tugas / Alasan Perintah</label><textarea rows={2} required value={pform.tugas} onChange={(e) => setPform({ ...pform, tugas: e.target.value })} /></div>
          </div>
          <div className="rowflex" style={{ marginTop: 14 }}><button className="btn" type="submit">Simpan Perintah</button><button className="btn ghost" type="button" onClick={() => setShowPerintahForm(false)}>Batal</button></div></form>
        )}
        {perintah.length === 0 ? <div className="empty">Belum ada perintah lembur.</div> : (
          <div style={{ overflowX: "auto" }}><table>
            <thead><tr><th>Karyawan</th><th>Tanggal</th><th>Rencana</th><th>Tugas</th><th>Dibuat Oleh</th><th>Status</th>{bisaPerintah && <th>Aksi</th>}</tr></thead>
            <tbody>{perintah.map((p) => (
              <tr key={p.id}>
                <td><b>{p.karyawan_nama}</b><br /><span style={{ fontSize: 12 }}>{p.divisi}</span></td>
                <td>{p.tanggal}</td><td>{p.jam_mulai_rencana}–{p.jam_selesai_rencana}</td>
                <td>{p.tugas}</td><td>{p.dibuat_oleh_nama || "—"}</td>
                <td><span className={`chip ${p.status === "AKTIF" ? "menunggu" : p.status === "TERPAKAI" ? "disetujui" : "ditolak"}`}>{p.status}</span></td>
                {bisaPerintah && <td>{p.status === "AKTIF" && <button className="btn small brick" onClick={() => batalkanPerintah(p)}>Batalkan</button>}</td>}
              </tr>))}</tbody>
          </table></div>
        )}
      </div>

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
                <td><b>{l.karyawan_nama}</b><br /><span style={{ fontSize: 12 }}>{l.divisi}</span>{l.perintah_id != null && <div style={{ marginTop: 6 }}><span className="chip disetujui">SPL #{l.perintah_id}</span></div>}{l.peringatan && <div style={{ marginTop: 6 }}><span className="chip terlambat">⚠️ {l.peringatan}</span></div>}</td>
                <td>{l.tanggal}</td><td>{l.jam_mulai}–{l.jam_selesai}{l.realisasi_mulai && l.realisasi_selesai && <div style={{ fontSize: 12 }}>Realisasi: {l.realisasi_mulai}–{l.realisasi_selesai}</div>}</td>
                <td>{l.jenis === "HARI_LIBUR" ? "Hari Libur" : "Hari Kerja"}</td>
                <td>{l.jenis === "HARI_LIBUR" ? (l.pola || "—") : "—"}{l.segmen && l.segmen.length > 0 && <div style={{ fontSize: 12 }}>{l.segmen.map((s, i) => <div key={i}>{s.pengali}× × {s.jam} jam = {rupiah(s.jumlah)}</div>)}</div>}</td>
                <td>{l.total_jam} jam{l.durasi_dibayar_menit != null && <div style={{ fontSize: 12 }}>Rencana {l.durasi_rencana_menit ?? "—"} mnt{l.durasi_realisasi_menit != null ? ` • Realisasi ${l.durasi_realisasi_menit} mnt` : ""} • <b>Dibayar {l.durasi_dibayar_menit} mnt</b></div>}</td><td>{rupiah(l.upah_sejam)}</td><td><b>{rupiah(l.total_upah)}</b></td>
                <td><span className={`chip ${l.status === "Disetujui" ? "disetujui" : l.status === "Ditolak" || l.status === "Dibatalkan" ? "ditolak" : "menunggu"}`}>{l.status_label || l.status}</span>{l.masuk_payroll && <div style={{ marginTop: 6 }}><span className="chip disetujui">Masuk Payroll</span></div>}
                {menunggu(l) && (l.karyawan_id === user?.karyawan_id || user?.peran === "Manajer") && (
                  <div style={{ marginTop: 8, display: "flex", gap: 4, flexWrap: "wrap", alignItems: "center" }}>
                    <input type="time" aria-label="Realisasi mulai" value={realisasiForm[l.id]?.mulai ?? l.realisasi_mulai ?? ""} onChange={(e) => setRealisasiForm((m) => ({ ...m, [l.id]: { mulai: e.target.value, selesai: m[l.id]?.selesai ?? l.realisasi_selesai ?? "" } }))} />
                    <input type="time" aria-label="Realisasi selesai" value={realisasiForm[l.id]?.selesai ?? l.realisasi_selesai ?? ""} onChange={(e) => setRealisasiForm((m) => ({ ...m, [l.id]: { mulai: m[l.id]?.mulai ?? l.realisasi_mulai ?? "", selesai: e.target.value } }))} />
                    <button className="btn small mustard" onClick={() => simpanRealisasi(l)}>Simpan Realisasi</button>
                  </div>
                )}</td>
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
