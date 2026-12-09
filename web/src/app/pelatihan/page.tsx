"use client";
import { useCallback, useEffect, useState } from "react";
import AppShell, { PageHead, ErrorBox } from "@/components/AppShell";
import DokumenPanel from "@/components/DokumenPanel";
import { api, asList, errMsg, KATEGORI_PELATIHAN, type Karyawan, type Pelatihan } from "@/lib/api";
import { useAuth } from "@/store/auth";

const KOSONG = { karyawan_id: 0, nama_pelatihan: "", penyelenggara: "", tanggal_mulai: "", tanggal_selesai: "", nomor_sertifikat: "", berlaku_sampai: "", keterangan: "" };

export default function PelatihanPage() {
  const user = useAuth((s) => s.user);
  const canManage = user?.peran === "Admin HR" || user?.peran === "Manajer";
  const isKaryawan = user?.peran === "Karyawan";
  const [list, setList] = useState<Pelatihan[]>([]);
  const [karyawan, setKaryawan] = useState<Karyawan[]>([]);
  const [form, setForm] = useState({ ...KOSONG });
  const [editId, setEditId] = useState<number | null>(null);
  const [panelId, setPanelId] = useState<number | null>(null);
  const [error, setError] = useState("");
  const [notice, setNotice] = useState("");

  const load = useCallback(async () => {
    try {
      setList(asList<Pelatihan>(await api.get("/pelatihan")));
      if (!isKaryawan) setKaryawan(asList<Karyawan>(await api.get("/karyawan")));
      setError("");
    } catch (e) { setError(errMsg(e)); }
  }, [isKaryawan]);
  useEffect(() => { load(); }, [load]);
  useEffect(() => { setForm((f) => (f.karyawan_id ? f : { ...f, karyawan_id: karyawan[0]?.id ?? 0 })); }, [karyawan]);

  async function simpan(e: React.FormEvent) {
    e.preventDefault();
    try {
      if (editId) await api.put(`/pelatihan/${editId}`, form);
      else await api.post("/pelatihan", form);
      setNotice(editId ? "Pelatihan diperbarui." : "Pelatihan tersimpan.");
      setForm({ ...KOSONG, karyawan_id: karyawan[0]?.id ?? 0 });
      setEditId(null);
      load();
    } catch (err) { setError(errMsg(err)); }
  }
  const chip = (s: string) => s === "KEDALUWARSA" ? "ditolak" : s === "MENDEKATI_KEDALUWARSA" ? "menunggu" : "disetujui";
  const label = (s: string) => s === "MENDEKATI_KEDALUWARSA" ? "Mendekati Kedaluwarsa" : s === "KEDALUWARSA" ? "Kedaluwarsa" : "Aktif";

  return (
    <AppShell>
      <PageHead title="Pelatihan & Sertifikasi" sub="Status sertifikat dihitung dari tanggal berlaku: Kedaluwarsa bila lewat, Mendekati Kedaluwarsa bila ≤ 60 hari lagi. Sertifikat fisik diunggah lewat panel dokumen (kategori Sertifikat)." />
      <ErrorBox error={error} />
      {notice && <div className="notice">✅ {notice}</div>}

      {canManage && (
        <div className="card" style={{ marginBottom: 18 }}>
          <h2 style={{ marginTop: 0 }}>{editId ? "Edit Pelatihan" : "Tambah Pelatihan"}</h2>
          <form onSubmit={simpan}>
            <div className="formgrid">
              <div><label>Karyawan</label>
                <select value={form.karyawan_id} onChange={(e) => setForm({ ...form, karyawan_id: Number(e.target.value) })}>
                  {karyawan.map((k) => <option key={k.id} value={k.id}>{k.nama} — {k.divisi}</option>)}
                </select>
              </div>
              <div><label>Nama Pelatihan</label><input required value={form.nama_pelatihan} onChange={(e) => setForm({ ...form, nama_pelatihan: e.target.value })} /></div>
              <div><label>Penyelenggara</label><input required value={form.penyelenggara} onChange={(e) => setForm({ ...form, penyelenggara: e.target.value })} /></div>
              <div><label>Tanggal Mulai</label><input type="date" required value={form.tanggal_mulai} onChange={(e) => setForm({ ...form, tanggal_mulai: e.target.value })} /></div>
              <div><label>Tanggal Selesai</label><input type="date" required value={form.tanggal_selesai} onChange={(e) => setForm({ ...form, tanggal_selesai: e.target.value })} /></div>
              <div><label>Nomor Sertifikat</label><input value={form.nomor_sertifikat} onChange={(e) => setForm({ ...form, nomor_sertifikat: e.target.value })} /></div>
              <div><label>Sertifikat Berlaku Sampai</label><input type="date" value={form.berlaku_sampai} onChange={(e) => setForm({ ...form, berlaku_sampai: e.target.value })} /></div>
              <div><label>Keterangan</label><input value={form.keterangan} onChange={(e) => setForm({ ...form, keterangan: e.target.value })} /></div>
            </div>
            <div className="rowflex" style={{ marginTop: 12 }}>
              <button className="btn" type="submit">{editId ? "Simpan Perubahan" : "Tambah"}</button>
              {editId && <button className="btn ghost" type="button" onClick={() => { setEditId(null); setForm({ ...KOSONG, karyawan_id: karyawan[0]?.id ?? 0 }); }}>Batal Edit</button>}
            </div>
          </form>
        </div>
      )}

      <div className="card">
        <h2 style={{ marginTop: 0 }}>Daftar Pelatihan</h2>
        {list.length === 0 ? <div className="empty">Belum ada pelatihan tercatat.</div> : (
          <div style={{ overflowX: "auto" }}>
            <table>
              <thead><tr><th>Karyawan</th><th>Pelatihan</th><th>Penyelenggara</th><th>Periode</th><th>No. Sertifikat</th><th>Berlaku Sampai</th><th>Status</th><th>Aksi</th></tr></thead>
              <tbody>
                {list.map((p) => (
                  <tr key={p.id}>
                    <td><b>{p.karyawan_nama}</b><br /><span style={{ fontSize: 12 }}>{p.divisi}</span></td>
                    <td>{p.nama_pelatihan}</td><td>{p.penyelenggara}</td>
                    <td>{p.tanggal_mulai} s/d {p.tanggal_selesai}</td>
                    <td>{p.nomor_sertifikat || "—"}</td><td>{p.berlaku_sampai || "—"}</td>
                    <td><span className={`chip ${chip(p.status_sertifikat)}`}>{label(p.status_sertifikat)}</span></td>
                    <td>
                      <div className="rowflex">
                        <button className="btn small" onClick={() => setPanelId(panelId === p.id ? null : p.id)}>Sertifikat</button>
                        {canManage && <button className="btn small mustard" onClick={() => { setEditId(p.id); setForm({ karyawan_id: p.karyawan_id, nama_pelatihan: p.nama_pelatihan, penyelenggara: p.penyelenggara, tanggal_mulai: p.tanggal_mulai, tanggal_selesai: p.tanggal_selesai, nomor_sertifikat: p.nomor_sertifikat || "", berlaku_sampai: p.berlaku_sampai || "", keterangan: p.keterangan || "" }); }}>Edit</button>}
                      </div>
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        )}
        {panelId && (
          <div style={{ marginTop: 16 }}>
            <DokumenPanel pemilikTipe="PELATIHAN" pemilikId={panelId} kategoriList={KATEGORI_PELATIHAN} bisaUnggah={canManage} bisaArsip={canManage} />
          </div>
        )}
      </div>
    </AppShell>
  );
}
