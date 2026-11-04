"use client";
import { useCallback, useEffect, useRef, useState } from "react";
import AppShell, { PageHead, ErrorBox } from "@/components/AppShell";
import DokumenPanel from "@/components/DokumenPanel";
import { api, asList, errMsg, rupiah, KATEGORI_KARYAWAN, type Karyawan } from "@/lib/api";
import { useAuth } from "@/store/auth";

// Status karyawan adalah ENUM domain tetap (bukan data) — daftar divisi
// TIDAK lagi hardcode: dimuat dinamis dari GET /karyawan/divisi (distinct
// divisi yang benar-benar ada di tabel karyawan).
const STATUS = ["Aktif", "Cuti", "Nonaktif"];
const EMPTY: Partial<Karyawan> = { nama: "", email: "", telepon: "", divisi: "", jabatan: "", status: "Aktif", tanggal_masuk: "", gaji_pokok: 0 };

export default function KaryawanPage() {
  const user = useAuth((s) => s.user);
  const isAdminHR = (user?.peran || "") === "Admin HR";
  const bisaUnggahDokumen = isAdminHR || (user?.peran || "") === "Manajer";
  const [list, setList] = useState<Karyawan[]>([]);
  const [divisiList, setDivisiList] = useState<string[]>([]);
  const [search, setSearch] = useState("");
  const [divisi, setDivisi] = useState("");
  const [status, setStatus] = useState("");
  const [error, setError] = useState("");
  const [notice, setNotice] = useState("");
  const [form, setForm] = useState<Partial<Karyawan> | null>(null);
  const timer = useRef<ReturnType<typeof setTimeout> | null>(null);

  const loadDivisi = useCallback(async () => {
    try { setDivisiList(asList<string>(await api.get("/karyawan/divisi"))); }
    catch { /* daftar divisi gagal dimuat: filter tetap bisa dipakai apa adanya */ }
  }, []);

  const load = useCallback(async (q = search, d = divisi, s = status) => {
    const params = new URLSearchParams();
    if (q) params.set("search", q);
    if (d) params.set("divisi", d);
    if (s) params.set("status", s);
    try { setList(asList<Karyawan>(await api.get(`/karyawan?${params.toString()}`))); setError(""); }
    catch (e) { setError(errMsg(e)); }
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [divisi, status]);

  useEffect(() => { load("", "", ""); loadDivisi(); }, []); // muat awal
  useEffect(() => {
    if (timer.current) clearTimeout(timer.current);
    timer.current = setTimeout(() => load(search, divisi, status), 350); // debounce pencarian — nilai filter diteruskan eksplisit agar tidak stale
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [search, divisi, status]);

  async function simpan(e: React.FormEvent) {
    e.preventDefault();
    if (!form) return;
    // Validasi dasar di klien sebelum kirim (API tetap validator utama).
    if (!(form.nama || "").trim()) { setError("Nama wajib diisi."); return; }
    if (!/^[^\s@]+@[^\s@]+\.[^\s@]+$/.test(form.email || "")) { setError("Format email tidak valid (contoh: nama@perusahaan.id)."); return; }
    if (!(form.divisi || "").trim()) { setError("Divisi wajib diisi — pilih dari daftar atau ketik divisi baru."); return; }
    if (Number(form.gaji_pokok || 0) <= 0) { setError("Gaji pokok harus lebih besar dari 0."); return; }
    const payload = { ...form, gaji_pokok: Number(form.gaji_pokok || 0) };
    try {
      if (form.id) { await api.put(`/karyawan/${form.id}`, payload); setNotice("Data karyawan diperbarui."); }
      else { await api.post("/karyawan", payload); setNotice("Karyawan baru ditambahkan."); }
      setForm(null); load(search, divisi, status); loadDivisi();
    } catch (err) { setError(errMsg(err)); }
  }

  // Karyawan TIDAK dihapus — yang berelasi dinonaktifkan agar seluruh
  // riwayatnya (absensi, cuti, payroll, kinerja) tetap tersimpan.
  async function ubahStatus(k: Karyawan, statusBaru: "Aktif" | "Nonaktif") {
    if (statusBaru === "Nonaktif") {
      const ok = window.confirm(
        `Nonaktifkan karyawan "${k.nama}"?\n\nData & seluruh riwayatnya (absensi, cuti, payroll, kinerja) TETAP tersimpan dan bisa dilihat. ` +
        `Selama Nonaktif: tidak dihitung dalam total karyawan dashboard, tidak masuk generate payroll, dan tidak bisa check-in atau mengajukan cuti. ` +
        `Karyawan dapat diaktifkan kembali kapan saja.`);
      if (!ok) return;
    }
    try {
      await api.put(`/karyawan/${k.id}/status`, { status: statusBaru });
      setNotice(statusBaru === "Nonaktif"
        ? `Karyawan "${k.nama}" dinonaktifkan. Riwayatnya tetap tersimpan.`
        : `Karyawan "${k.nama}" diaktifkan kembali.`);
      load(search, divisi, status);
    } catch (err) { setError(errMsg(err)); }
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
              {divisiList.map((d) => <option key={d}>{d}</option>)}
            </select>
          </div>
          <div>
            <label>Status</label>
            <select value={status} onChange={(e) => setStatus(e.target.value)}>
              <option value="">Semua Status</option>
              {STATUS.map((s) => <option key={s}>{s}</option>)}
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
                        {isAdminHR && (k.status === "Nonaktif"
                          ? <button className="btn small olive" onClick={() => ubahStatus(k, "Aktif")}>Aktifkan</button>
                          : <button className="btn small brick" onClick={() => ubahStatus(k, "Nonaktif")}>Nonaktifkan</button>)}
                      </div>
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        )}
        {!isAdminHR && <p style={{ fontSize: 13 }}>Mengaktifkan/menonaktifkan karyawan hanya dapat dilakukan Admin HR.</p>}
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
                <div><label>Divisi (pilih atau ketik baru)</label>
                  <input list="daftar-divisi" required value={form.divisi || ""} onChange={(e) => setForm({ ...form, divisi: e.target.value })} placeholder="Pilih / ketik divisi…" />
                  <datalist id="daftar-divisi">
                    {divisiList.map((d) => <option key={d} value={d} />)}
                  </datalist>
                </div>
                <div><label>Jabatan</label><input required value={form.jabatan || ""} onChange={(e) => setForm({ ...form, jabatan: e.target.value })} /></div>
                <div><label>Status</label>
                  <select value={form.status || "Aktif"} onChange={(e) => setForm({ ...form, status: e.target.value })}>
                    {STATUS.map((s) => <option key={s}>{s}</option>)}
                  </select>
                </div>
                <div><label>Tanggal Masuk</label><input type="date" required value={form.tanggal_masuk || ""} onChange={(e) => setForm({ ...form, tanggal_masuk: e.target.value })} /></div>
                <div className="full"><label>Gaji Pokok (Rp)</label><input type="number" min={1} required value={form.gaji_pokok ?? 0} onChange={(e) => setForm({ ...form, gaji_pokok: Number(e.target.value) })} /></div>
              </div>
              <div className="rowflex" style={{ marginTop: 16 }}>
                <button className="btn" type="submit">Simpan</button>
                <button className="btn ghost" type="button" onClick={() => setForm(null)}>Batal</button>
              </div>
            </form>
            {/* Dokumen hanya untuk karyawan yang sudah tersimpan (mode edit);
                panel ditaruh di luar <form> karyawan agar form unggahnya tidak bersarang. */}
            {form.id ? (
              <DokumenPanel
                pemilikTipe="KARYAWAN"
                pemilikId={form.id}
                kategoriList={KATEGORI_KARYAWAN}
                bisaUnggah={bisaUnggahDokumen}
                bisaArsip={isAdminHR}
              />
            ) : null}
          </div>
        </div>
      )}
    </AppShell>
  );
}
