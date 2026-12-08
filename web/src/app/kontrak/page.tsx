"use client";
import { useCallback, useEffect, useState } from "react";
import AppShell, { PageHead, ErrorBox } from "@/components/AppShell";
import { api, asList, errMsg, rupiah, type Karyawan, type Kontrak } from "@/lib/api";

function LencanaSisa({ sisa }: { sisa?: number | null }) {
  if (sisa == null) return null;
  if (sisa <= 7) return <span className="chip ditolak">H-7 • {sisa} hari lagi</span>;
  if (sisa <= 30) return <span className="chip menunggu">H-30 • {sisa} hari lagi</span>;
  return <span className="chip default">{sisa} hari lagi</span>;
}

export default function KontrakPage() {
  const [list, setList] = useState<Kontrak[]>([]);
  const [karyawan, setKaryawan] = useState<Karyawan[]>([]);
  const [jenis, setJenis] = useState("");
  const [status, setStatus] = useState("");
  const [error, setError] = useState("");
  const [notice, setNotice] = useState("");
  const [showForm, setShowForm] = useState(false);
  const [form, setForm] = useState({ karyawan_id: 0, jenis: "PKWT", nomor_kontrak: "", tanggal_mulai: "", tanggal_selesai: "", masa_percobaan_bulan: 0, catatan: "" });
  const [perpanjangId, setPerpanjangId] = useState<number | null>(null);
  const [formPerpanjang, setFormPerpanjang] = useState({ tanggal_selesai_baru: "", nomor_kontrak_baru: "", tanggal_mulai_baru: "" });

  const load = useCallback(async () => {
    try {
      const params = new URLSearchParams();
      if (jenis) params.set("jenis", jenis);
      if (status) params.set("status", status);
      const q = params.toString() ? `?${params.toString()}` : "";
      setList(asList<Kontrak>(await api.get(`/kontrak${q}`)));
      const ks = asList<Karyawan>(await api.get("/karyawan"));
      setKaryawan(ks);
      setForm((f) => ({ ...f, karyawan_id: f.karyawan_id || (ks[0]?.id ?? 0) }));
      setError("");
    } catch (e) { setError(errMsg(e)); }
  }, [jenis, status]);
  useEffect(() => { load(); }, [load]);

  async function tambah(e: React.FormEvent) {
    e.preventDefault();
    try {
      const payload: Record<string, unknown> = {
        karyawan_id: form.karyawan_id, jenis: form.jenis, nomor_kontrak: form.nomor_kontrak,
        tanggal_mulai: form.tanggal_mulai,
        tanggal_selesai: form.tanggal_selesai || undefined,
        catatan: form.catatan || undefined,
      };
      if (form.jenis === "PKWTT" && form.masa_percobaan_bulan) payload.masa_percobaan_bulan = Number(form.masa_percobaan_bulan);
      await api.post("/kontrak", payload);
      setNotice("Kontrak baru ditambahkan."); setShowForm(false); load();
    } catch (err) { setError(errMsg(err)); }
  }

  async function selesaikan(k: Kontrak) {
    if (!window.confirm(`Selesaikan kontrak "${k.nomor_kontrak}" untuk ${k.karyawan_nama}? Status menjadi Berakhir.`)) return;
    try {
      const hasil = await api.put<Kontrak>(`/kontrak/${k.id}/status`, { status: "Berakhir" });
      setNotice(hasil && hasil.kompensasi != null ? `Kontrak berakhir. Kompensasi PKWT: ${rupiah(hasil.kompensasi)}.` : "Kontrak ditandai berakhir.");
      load();
    } catch (err) { setError(errMsg(err)); }
  }
  async function konversi(k: Kontrak) {
    if (!window.confirm(`Konversi kontrak PKWT "${k.nomor_kontrak}" menjadi PKWTT?`)) return;
    try { await api.put(`/kontrak/${k.id}/status`, { status: "Dikonversi" }); setNotice("Kontrak dikonversi menjadi PKWTT."); load(); }
    catch (err) { setError(errMsg(err)); }
  }
  async function perpanjang(e: React.FormEvent) {
    e.preventDefault();
    if (!perpanjangId) return;
    const lama = list.find((k) => k.id === perpanjangId);
    try {
      // Kirim nama field sesuai kontrak tugas DAN nama field backend asli
      // (backend mengabaikan field tak dikenal) agar keduanya terpenuhi.
      await api.post(`/kontrak/${perpanjangId}/perpanjang`, {
        tanggal_selesai_baru: formPerpanjang.tanggal_selesai_baru,
        nomor_kontrak_baru: formPerpanjang.nomor_kontrak_baru || undefined,
        nomor_kontrak: formPerpanjang.nomor_kontrak_baru || (lama ? `${lama.nomor_kontrak}-P` : ""),
        tanggal_mulai: formPerpanjang.tanggal_mulai_baru || lama?.tanggal_selesai || "",
        tanggal_selesai: formPerpanjang.tanggal_selesai_baru,
      });
      setNotice("Kontrak diperpanjang (baris baru tertaut dibuat)."); setPerpanjangId(null); load();
    } catch (err) { setError(errMsg(err)); }
  }

  return (
    <AppShell>
      <PageHead title="Kontrak Kerja" sub="PKWT & PKWTT, pengingat masa berakhir, kompensasi, perpanjangan, dan konversi.">
        <button className="btn" onClick={() => setShowForm(!showForm)}>+ Tambah Kontrak</button>
      </PageHead>
      <ErrorBox error={error} />
      {notice && <div className="notice">✅ {notice}</div>}

      {showForm && (
        <div className="card" style={{ marginBottom: 18 }}>
          <h2 style={{ marginTop: 0 }}>Tambah Kontrak</h2>
          <form onSubmit={tambah}><div className="formgrid">
            <div><label>Karyawan</label><select value={form.karyawan_id} onChange={(e) => setForm({ ...form, karyawan_id: Number(e.target.value) })}>{karyawan.filter((k) => k.status !== "Nonaktif").map((k) => <option key={k.id} value={k.id}>{k.nama}</option>)}</select></div>
            <div><label>Jenis</label><select value={form.jenis} onChange={(e) => setForm({ ...form, jenis: e.target.value })}><option>PKWT</option><option>PKWTT</option></select></div>
            <div><label>Nomor Kontrak</label><input required value={form.nomor_kontrak} onChange={(e) => setForm({ ...form, nomor_kontrak: e.target.value })} /></div>
            <div><label>Tanggal Mulai</label><input type="date" required value={form.tanggal_mulai} onChange={(e) => setForm({ ...form, tanggal_mulai: e.target.value })} /></div>
            <div><label>Tanggal Selesai</label><input type="date" value={form.tanggal_selesai} onChange={(e) => setForm({ ...form, tanggal_selesai: e.target.value })} /></div>
            {form.jenis === "PKWTT" && <div><label>Masa Percobaan (bulan)</label><input type="number" min={0} value={form.masa_percobaan_bulan} onChange={(e) => setForm({ ...form, masa_percobaan_bulan: Number(e.target.value) })} /></div>}
            <div className="full"><label>Catatan</label><textarea rows={2} value={form.catatan} onChange={(e) => setForm({ ...form, catatan: e.target.value })} /></div>
          </div>
          <div className="rowflex" style={{ marginTop: 14 }}><button className="btn" type="submit">Simpan</button><button className="btn ghost" type="button" onClick={() => setShowForm(false)}>Batal</button></div></form>
        </div>
      )}

      {perpanjangId !== null && (
        <div className="card" style={{ marginBottom: 18 }}>
          <h2 style={{ marginTop: 0 }}>Perpanjang Kontrak #{perpanjangId}</h2>
          <form onSubmit={perpanjang}><div className="formgrid">
            <div><label>Tanggal Mulai Baru</label><input type="date" value={formPerpanjang.tanggal_mulai_baru} onChange={(e) => setFormPerpanjang({ ...formPerpanjang, tanggal_mulai_baru: e.target.value })} /></div>
            <div><label>Tanggal Selesai Baru</label><input type="date" required value={formPerpanjang.tanggal_selesai_baru} onChange={(e) => setFormPerpanjang({ ...formPerpanjang, tanggal_selesai_baru: e.target.value })} /></div>
            <div className="full"><label>Nomor Kontrak Baru (opsional)</label><input value={formPerpanjang.nomor_kontrak_baru} onChange={(e) => setFormPerpanjang({ ...formPerpanjang, nomor_kontrak_baru: e.target.value })} placeholder="Kosongkan untuk nomor lanjutan otomatis" /></div>
          </div>
          <div className="rowflex" style={{ marginTop: 14 }}><button className="btn" type="submit">Perpanjang</button><button className="btn ghost" type="button" onClick={() => setPerpanjangId(null)}>Batal</button></div></form>
        </div>
      )}

      <div className="card">
        <div className="toolbar">
          <div><label>Jenis</label><select value={jenis} onChange={(e) => setJenis(e.target.value)}><option value="">Semua Jenis</option><option>PKWT</option><option>PKWTT</option></select></div>
          <div><label>Status</label><select value={status} onChange={(e) => setStatus(e.target.value)}><option value="">Semua Status</option><option>Berjalan</option><option>Berakhir</option><option>Diperpanjang</option><option>Dikonversi</option></select></div>
        </div>
        {list.length === 0 ? <div className="empty">Tidak ada kontrak pada filter ini.</div> : (
          <div style={{ overflowX: "auto" }}><table>
            <thead><tr><th>Karyawan</th><th>Jenis</th><th>Nomor</th><th>Mulai – Selesai</th><th>Gaji Pokok</th><th>Estimasi Kompensasi</th><th>Status</th><th>Sisa</th><th>Aksi</th></tr></thead>
            <tbody>{list.map((k) => (
              <tr key={k.id}>
                <td><b>{k.karyawan_nama}</b><br /><span style={{ fontSize: 12 }}>{k.divisi} • {k.jabatan}</span></td>
                <td>{k.jenis}</td><td>{k.nomor_kontrak}</td>
                <td>{k.tanggal_mulai} – {k.tanggal_selesai || "—"}</td>
                <td>{rupiah(k.gaji_pokok)}</td>
                <td>{k.jenis === "PKWT" ? rupiah(k.kompensasi ?? k.estimasi_kompensasi) : "—"}</td>
                <td><span className={`chip ${k.status === "Berjalan" ? "aktif" : "nonaktif"}`}>{k.status}</span></td>
                <td><LencanaSisa sisa={k.sisa_hari} /></td>
                <td>{k.status === "Berjalan" && <div className="rowflex">
                  <button className="btn small brick" onClick={() => selesaikan(k)}>Selesaikan</button>
                  <button className="btn small mustard" onClick={() => { setPerpanjangId(k.id); setFormPerpanjang({ tanggal_selesai_baru: "", nomor_kontrak_baru: "", tanggal_mulai_baru: k.tanggal_selesai || "" }); }}>Perpanjang</button>
                  {k.jenis === "PKWT" && <button className="btn small olive" onClick={() => konversi(k)}>Konversi PKWTT</button>}
                </div>}</td>
              </tr>))}</tbody>
          </table></div>
        )}
      </div>
    </AppShell>
  );
}
