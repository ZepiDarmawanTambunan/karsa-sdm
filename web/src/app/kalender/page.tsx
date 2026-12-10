"use client";
import { useCallback, useEffect, useState } from "react";
import AppShell, { PageHead, ErrorBox } from "@/components/AppShell";
import { api, asList, errMsg, type HariLibur, type JenisCuti } from "@/lib/api";
import { useAuth } from "@/store/auth";

const NAMA_BULAN = ["Januari","Februari","Maret","April","Mei","Juni","Juli","Agustus","September","Oktober","November","Desember"];

export default function KalenderPage() {
  const user = useAuth((s) => s.user);
  const bisaKelola = (user?.peran || "") === "Admin HR" || (user?.peran || "") === "Manajer";
  const [tahun, setTahun] = useState(2026);
  const [libur, setLibur] = useState<HariLibur[]>([]);
  const [jenisCuti, setJenisCuti] = useState<JenisCuti[]>([]);
  const [error, setError] = useState("");
  const [notice, setNotice] = useState("");
  const [showForm, setShowForm] = useState(false);
  const [form, setForm] = useState({ tanggal: "", nama: "", jenis: "NASIONAL" });

  const load = useCallback(async () => {
    try {
      setLibur(asList<HariLibur>(await api.get(`/kalender/libur?tahun=${tahun}`)));
      setJenisCuti(asList<JenisCuti>(await api.get("/jenis-cuti")));
      setError("");
    } catch (e) { setError(errMsg(e)); }
  }, [tahun]);
  useEffect(() => { load(); }, [load]);

  const [editId, setEditId] = useState<number | null>(null);
  async function tambah(e: React.FormEvent) {
    e.preventDefault();
    try {
      if (editId) { await api.put(`/kalender/libur/${editId}`, form); setNotice("Hari libur diperbarui."); }
      else { await api.post("/kalender/libur", form); setNotice("Hari libur ditambahkan."); }
      setShowForm(false); setEditId(null); setForm({ tanggal: "", nama: "", jenis: "NASIONAL" }); load();
    }
    catch (err) { setError(errMsg(err)); }
  }
  function bukaUbah(h: HariLibur) {
    setEditId(h.id);
    setForm({ tanggal: h.tanggal, nama: h.nama, jenis: h.jenis });
    setShowForm(true);
  }
  async function nonaktifkan(h: HariLibur) {
    if (!window.confirm(`Nonaktifkan hari libur "${h.nama}" (${h.tanggal})?`)) return;
    try { await api.put(`/kalender/libur/${h.id}/status`, { aktif: false }); setNotice("Hari libur dinonaktifkan."); load(); }
    catch (err) { setError(errMsg(err)); }
  }
  async function aktifkan(h: HariLibur) {
    try { await api.put(`/kalender/libur/${h.id}/status`, { aktif: true }); setNotice(`Hari libur "${h.nama}" diaktifkan kembali.`); load(); }
    catch (err) { setError(errMsg(err)); }
  }
  async function toggleLembur(h: HariLibur) {
    const baru = !h.lembur_berlaku;
    if (!baru && !window.confirm(`Tetapkan "${h.nama}" (${h.tanggal}) sebagai BUKAN hari lembur? Pengajuan lembur pada tanggal ini akan ditolak.`)) return;
    try {
      await api.put(`/kalender/libur/${h.id}/lembur-berlaku`, { lembur_berlaku: baru });
      setNotice(baru ? `Lembur berlaku pada "${h.nama}".` : `"${h.nama}" ditetapkan bukan hari lembur.`);
      load();
    } catch (err) { setError(errMsg(err)); }
  }

  return (
    <AppShell>
      <PageHead title="Kalender & Jenis Cuti" sub="Hari libur nasional, cuti bersama, dan hari khusus perusahaan — serta master jenis cuti.">
        {bisaKelola && <button className="btn" onClick={() => { setEditId(null); setForm({ tanggal: "", nama: "", jenis: "NASIONAL" }); setShowForm(!showForm); }}>+ Tambah Hari Libur</button>}
      </PageHead>
      <ErrorBox error={error} />
      {notice && <div className="notice">✅ {notice}</div>}

      {showForm && bisaKelola && (
        <div className="card" style={{ marginBottom: 18 }}>
          <h2 style={{ marginTop: 0 }}>{editId ? "Ubah Hari Libur" : "Tambah Hari Libur"}</h2>
          <form onSubmit={tambah}><div className="formgrid">
            <div><label>Tanggal</label><input type="date" required value={form.tanggal} onChange={(e) => setForm({ ...form, tanggal: e.target.value })} /></div>
            <div><label>Jenis</label><select value={form.jenis} onChange={(e) => setForm({ ...form, jenis: e.target.value })}><option value="NASIONAL">Nasional</option><option value="CUTI_BERSAMA">Cuti Bersama</option><option value="KHUSUS">Khusus Perusahaan</option></select></div>
            <div className="full"><label>Nama Hari Libur</label><input required value={form.nama} onChange={(e) => setForm({ ...form, nama: e.target.value })} /></div>
          </div>
          <div className="rowflex" style={{ marginTop: 14 }}><button className="btn" type="submit">Simpan</button><button className="btn ghost" type="button" onClick={() => { setShowForm(false); setEditId(null); }}>Batal</button></div></form>
        </div>
      )}

      <div className="card" style={{ marginBottom: 18 }}>
        <div className="toolbar"><div><label>Tahun</label>
          <select value={tahun} onChange={(e) => setTahun(Number(e.target.value))}>{[2025, 2026, 2027].map((t) => <option key={t} value={t}>{t}</option>)}</select>
        </div><div style={{ fontWeight: 800 }}>{libur.length} hari libur tercatat</div></div>
        {libur.length === 0 ? <div className="empty">Belum ada hari libur untuk tahun {tahun}.</div> :
          NAMA_BULAN.map((bulan, idx) => {
            const rows = libur.filter((h) => {
              const d = new Date(`${h.tanggal}T00:00:00`);
              return !Number.isNaN(d.getTime()) && d.getMonth() === idx;
            });
            if (rows.length === 0) return null;
            return (
              <div key={bulan} style={{ marginBottom: 16 }}>
                <h3 style={{ margin: "10px 0 6px" }}>{bulan} {tahun}</h3>
                <div style={{ overflowX: "auto" }}><table>
                  <thead><tr><th>Tanggal</th><th>Nama</th><th>Jenis</th><th>Status</th><th>Lembur</th>{bisaKelola && <th>Aksi</th>}</tr></thead>
                  <tbody>{rows.map((h) => <tr key={h.id}><td>{h.tanggal}</td><td><b>{h.nama}</b></td><td>{h.jenis}</td><td><span className={`chip ${h.aktif ? "aktif" : "nonaktif"}`}>{h.aktif ? "Aktif" : "Nonaktif"}</span></td><td>{h.lembur_berlaku ? <span className="chip disetujui">Berlaku</span> : <span className="chip ditolak">Tidak berlaku</span>}</td>{bisaKelola && <td><div className="rowflex">{h.aktif && <button className="btn small ghost" onClick={() => bukaUbah(h)}>Ubah</button>}{h.aktif && <button className="btn small olive" onClick={() => toggleLembur(h)}>{h.lembur_berlaku ? "Jadikan Bukan Hari Lembur" : "Jadikan Hari Lembur"}</button>}{h.aktif ? <button className="btn small brick" onClick={() => nonaktifkan(h)}>Nonaktifkan</button> : <button className="btn small olive" onClick={() => aktifkan(h)}>Aktifkan</button>}</div></td>}</tr>)}</tbody>
                </table></div>
              </div>
            );
          })}
      </div>

      <div className="card">
        <h2 style={{ marginTop: 0 }}>Master Jenis Cuti</h2>
        <p style={{ fontSize: 13, marginTop: 0 }}>Daftar ini dikelola sebagai data master di server (hanya-baca di halaman ini).</p>
        {jenisCuti.length === 0 ? <div className="empty">Belum ada jenis cuti.</div> : (
          <div style={{ overflowX: "auto" }}><table>
            <thead><tr><th>Kode</th><th>Nama</th><th>Kuota</th><th>Satuan</th><th>Berbayar</th><th>Butuh Lampiran</th><th>Status</th></tr></thead>
            <tbody>{jenisCuti.map((j) => <tr key={j.id}><td>{j.kode}</td><td><b>{j.nama}</b></td><td>{j.kuota_hari == null ? "Tanpa kuota" : j.kuota_hari}</td><td>{j.satuan_kuota}</td><td>{j.berbayar ? "Ya" : "Tidak"}</td><td>{j.butuh_lampiran ? `Ya${j.kategori_lampiran ? ` (${j.kategori_lampiran})` : ""}` : "Tidak"}</td><td><span className={`chip ${j.aktif ? "aktif" : "nonaktif"}`}>{j.aktif ? "Aktif" : "Nonaktif"}</span></td></tr>)}</tbody>
          </table></div>
        )}
      </div>
    </AppShell>
  );
}
