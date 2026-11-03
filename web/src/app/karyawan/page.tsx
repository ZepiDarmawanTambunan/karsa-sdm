"use client";
import { useCallback, useEffect, useRef, useState } from "react";
import AppShell, { PageHead, ErrorBox } from "@/components/AppShell";
import { api, asList, errMsg, rupiah, type Karyawan } from "@/lib/api";

const DIVISI = ["Produksi", "Pemasaran", "Keuangan", "Teknologi", "Operasional"];
const EMPTY: Partial<Karyawan> = { nama: "", email: "", telepon: "", divisi: "Produksi", jabatan: "", status: "Aktif", tanggal_masuk: "", gaji_pokok: 0 };

export default function KaryawanPage() {
  const [list, setList] = useState<Karyawan[]>([]);
  const [search, setSearch] = useState("");
  const [divisi, setDivisi] = useState("");
  const [status, setStatus] = useState("");
  const [error, setError] = useState("");
  const [notice, setNotice] = useState("");
  const [form, setForm] = useState<Partial<Karyawan> | null>(null);
  const timer = useRef<ReturnType<typeof setTimeout> | null>(null);

  const load = useCallback(async (q = search, d = divisi, s = status) => {
    const params = new URLSearchParams();
    if (q) params.set("search", q);
    if (d) params.set("divisi", d);
    if (s) params.set("status", s);
    try { setList(asList<Karyawan>(await api.get(`/karyawan?${params.toString()}`))); setError(""); }
    catch (e) { setError(errMsg(e)); }
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [divisi, status]);

  useEffect(() => { load("", "", ""); }, []); // muat awal
  useEffect(() => {
    if (timer.current) clearTimeout(timer.current);
    timer.current = setTimeout(() => load(search, divisi, status), 350); // debounce pencarian — nilai filter diteruskan eksplisit agar tidak stale
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [search, divisi, status]);

  async function simpan(e: React.FormEvent) {
    e.preventDefault();
    if (!form) return;
    const payload = { ...form, gaji_pokok: Number(form.gaji_pokok || 0) };
    try {
      if (form.id) { await api.put(`/karyawan/${form.id}`, payload); setNotice("Data karyawan diperbarui."); }
      else { await api.post("/karyawan", payload); setNotice("Karyawan baru ditambahkan."); }
      setForm(null); load(search, divisi, status);
    } catch (err) { setError(errMsg(err)); }
  }

  async function hapus(k: Karyawan) {
    if (!window.confirm(`Hapus karyawan "${k.nama}"? Tindakan ini tidak dapat dibatalkan.`)) return;
    try { await api.del(`/karyawan/${k.id}`); setNotice(`Karyawan "${k.nama}" dihapus.`); load(search, divisi, status); }
    catch (err) { setError(errMsg(err)); }
  }

  return (
    <AppShell>
      <PageHead title="Karyawan" sub="Direktori seluruh karyawan KARSA.">
        <button className="btn" onClick={() => setForm({ ...EMPTY })}>+ Tambah Karyawan</button>
      </PageHead>
      <ErrorBox error={error} />
      {notice && <div className="notice">✅ {notice}</div>}

      <div className="card">
        <div className="toolbar">
          <div style={{ flex: 1, minWidth: 220 }}>
            <label>Cari nama / email / jabatan</label>
            <input value={search} onChange={(e) => setSearch(e.target.value)} placeholder="Ketik untuk mencari…" />
          </div>
          <div>
            <label>Divisi</label>
            <select value={divisi} onChange={(e) => setDivisi(e.target.value)}>
              <option value="">Semua Divisi</option>
              {DIVISI.map((d) => <option key={d}>{d}</option>)}
            </select>
          </div>
          <div>
            <label>Status</label>
            <select value={status} onChange={(e) => setStatus(e.target.value)}>
              <option value="">Semua Status</option>
              <option>Aktif</option><option>Cuti</option><option>Nonaktif</option>
            </select>
          </div>
        </div>

        {list.length === 0 ? <div className="empty">Tidak ada karyawan yang cocok.</div> : (
          <div style={{ overflowX: "auto" }}>
            <table>
              <thead><tr><th>Nama</th><th>Email</th><th>Telepon</th><th>Divisi</th><th>Jabatan</th><th>Status</th><th>Tgl Masuk</th><th>Gaji Pokok</th><th>Aksi</th></tr></thead>
              <tbody>
                {list.map((k) => (
                  <tr key={k.id}>
                    <td><b>{k.nama}</b></td><td>{k.email}</td><td>{k.telepon}</td><td>{k.divisi}</td>
                    <td>{k.jabatan}</td>
                    <td><span className={`chip ${k.status === "Aktif" ? "aktif" : k.status === "Cuti" ? "menunggu" : "nonaktif"}`}>{k.status}</span></td>
                    <td>{k.tanggal_masuk}</td><td>{rupiah(k.gaji_pokok)}</td>
                    <td>
                      <div className="rowflex">
                        <button className="btn small mustard" onClick={() => setForm({ ...k })}>Edit</button>
                        <button className="btn small brick" onClick={() => hapus(k)}>Hapus</button>
                      </div>
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        )}
      </div>

      {form && (
        <div className="modal-bg" role="dialog" aria-modal="true">
          <div className="modal">
            <h2 style={{ marginTop: 0 }}>{form.id ? "Edit Karyawan" : "Tambah Karyawan"}</h2>
            <form onSubmit={simpan}>
              <div className="formgrid">
                <div className="full"><label>Nama Lengkap</label><input required value={form.nama || ""} onChange={(e) => setForm({ ...form, nama: e.target.value })} /></div>
                <div><label>Email</label><input type="email" required value={form.email || ""} onChange={(e) => setForm({ ...form, email: e.target.value })} /></div>
                <div><label>Telepon</label><input value={form.telepon || ""} onChange={(e) => setForm({ ...form, telepon: e.target.value })} /></div>
                <div><label>Divisi</label>
                  <select value={form.divisi || "Operasional"} onChange={(e) => setForm({ ...form, divisi: e.target.value })}>
                    {DIVISI.map((d) => <option key={d}>{d}</option>)}
                  </select>
                </div>
                <div><label>Jabatan</label><input value={form.jabatan || ""} onChange={(e) => setForm({ ...form, jabatan: e.target.value })} /></div>
                <div><label>Status</label>
                  <select value={form.status || "Aktif"} onChange={(e) => setForm({ ...form, status: e.target.value })}>
                    <option>Aktif</option><option>Cuti</option><option>Nonaktif</option>
                  </select>
                </div>
                <div><label>Tanggal Masuk</label><input type="date" value={form.tanggal_masuk || ""} onChange={(e) => setForm({ ...form, tanggal_masuk: e.target.value })} /></div>
                <div className="full"><label>Gaji Pokok (Rp)</label><input type="number" min={0} value={form.gaji_pokok ?? 0} onChange={(e) => setForm({ ...form, gaji_pokok: Number(e.target.value) })} /></div>
              </div>
              <div className="rowflex" style={{ marginTop: 16 }}>
                <button className="btn" type="submit">Simpan</button>
                <button className="btn ghost" type="button" onClick={() => setForm(null)}>Batal</button>
              </div>
            </form>
          </div>
        </div>
      )}
    </AppShell>
  );
}
