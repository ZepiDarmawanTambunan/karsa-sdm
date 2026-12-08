"use client";
import { useCallback, useEffect, useState } from "react";
import AppShell, { PageHead, ErrorBox } from "@/components/AppShell";
import DokumenPanel from "@/components/DokumenPanel";
import { api, asList, downloadWithAuth, errMsg, rupiah, KATEGORI_DINAS, type Dokumen, type Karyawan, type Perjalanan } from "@/lib/api";
import { useAuth } from "@/store/auth";

/** Durasi inklusif dalam hari dari tanggal berangkat s/d kembali (YYYY-MM-DD). */
function durasiHari(mulai: string, selesai: string): number {
  const a = new Date(`${mulai}T00:00:00`);
  const b = new Date(`${selesai}T00:00:00`);
  if (Number.isNaN(a.getTime()) || Number.isNaN(b.getTime())) return 0;
  return Math.floor((b.getTime() - a.getTime()) / 86400000) + 1;
}

const FORM_AWAL = {
  karyawan_id: 0, tujuan: "", keperluan: "",
  tanggal_berangkat: "", tanggal_kembali: "",
  biaya_transport: 0, biaya_penginapan: 0, uang_harian: 0,
};

export default function PerjalananPage() {
  const user = useAuth((s) => s.user);
  const isKaryawan = (user?.peran || "").toLowerCase().includes("karyawan");
  const isAdminHR = (user?.peran || "") === "Admin HR";
  const [list, setList] = useState<Perjalanan[]>([]);
  const [lampiran, setLampiran] = useState<Record<number, number>>({});
  const [panelId, setPanelId] = useState<number | null>(null);
  const [karyawan, setKaryawan] = useState<Karyawan[]>([]);
  const [status, setStatus] = useState("");
  const [error, setError] = useState("");
  const [notice, setNotice] = useState("");
  const [form, setForm] = useState(FORM_AWAL);
  const [showForm, setShowForm] = useState(false);

  const load = useCallback(async () => {
    try {
      const q = status ? `?status=${encodeURIComponent(status)}` : "";
      const rows = asList<Perjalanan>(await api.get(`/perjalanan${q}`));
      setList(rows);
      const ks = asList<Karyawan>(await api.get("/karyawan"));
      setKaryawan(ks);
      setForm((f) => ({ ...f, karyawan_id: f.karyawan_id || (ks[0]?.id ?? 0) }));
      setError("");
      // Jumlah lampiran aktif per pengajuan (penanda di daftar).
      // Kegagalan di sini ditampilkan terbuka lewat banner error halaman.
      try {
        const entries = await Promise.all(rows.map(async (p) => {
          const docs = asList<Dokumen>(await api.get(`/perjalanan/${p.id}/dokumen`));
          return [p.id, docs.length] as const;
        }));
        setLampiran(Object.fromEntries(entries));
      } catch (e) { setError(`Lampiran perjalanan gagal dimuat: ${errMsg(e)}`); }
    } catch (e) { setError(errMsg(e)); }
  }, [status]);
  useEffect(() => { load(); }, [load]);

  // Pratinjau total sama dengan rumus server: transport + penginapan
  // + uang harian x jumlah hari inklusif. Server tetap penghitung akhir.
  const hari = durasiHari(form.tanggal_berangkat, form.tanggal_kembali);
  const totalPratinjau = (Number(form.biaya_transport) || 0) + (Number(form.biaya_penginapan) || 0)
    + (Number(form.uang_harian) || 0) * Math.max(0, hari);

  async function ajukan(e: React.FormEvent) {
    e.preventDefault();
    if (form.tanggal_berangkat && form.tanggal_kembali && form.tanggal_kembali < form.tanggal_berangkat) {
      setError("Tanggal kembali tidak boleh lebih awal dari tanggal berangkat.");
      return;
    }
    try {
      await api.post("/perjalanan", {
        ...form,
        biaya_transport: Number(form.biaya_transport) || 0,
        biaya_penginapan: Number(form.biaya_penginapan) || 0,
        uang_harian: Number(form.uang_harian) || 0,
      });
      setNotice("Pengajuan perjalanan dinas terkirim.");
      setShowForm(false);
      setForm((f) => ({ ...FORM_AWAL, karyawan_id: f.karyawan_id }));
      load();
    } catch (err) { setError(errMsg(err)); }
  }
  async function putuskan(id: number, s: "Disetujui" | "Ditolak") {
    try { await api.put(`/perjalanan/${id}/status`, { status: s }); setNotice(`Pengajuan ${s === "Disetujui" ? "disetujui" : "ditolak"}.`); load(); }
    catch (err) { setError(errMsg(err)); }
  }
  async function ekspor() {
    try { await downloadWithAuth("/perjalanan/ekspor", "perjalanan-dinas.csv"); setNotice("Berkas CSV diunduh."); }
    catch (err) { setError(errMsg(err)); }
  }

  return (
    <AppShell>
      <PageHead title="Perjalanan Dinas" sub="Pengajuan, persetujuan, biaya, dan lampiran perjalanan dinas. Persetujuan membuat absensi berstatus Dinas.">
        <div className="rowflex">
          <button className="btn ghost" onClick={ekspor}>⬇ Ekspor CSV</button>
          <button className="btn" onClick={() => setShowForm(!showForm)}>+ Ajukan Perjalanan</button>
        </div>
      </PageHead>
      <ErrorBox error={error} />
      {notice && <div className="notice">✅ {notice}</div>}

      {showForm && (
        <div className="card" style={{ marginBottom: 18 }}>
          <h2 style={{ marginTop: 0 }}>Form Pengajuan Perjalanan Dinas</h2>
          <form onSubmit={ajukan}>
            <div className="formgrid">
              <div><label>Karyawan</label>
                <select value={form.karyawan_id} onChange={(e) => setForm({ ...form, karyawan_id: Number(e.target.value) })}>
                  {karyawan.map((k) => <option key={k.id} value={k.id}>{k.nama}{k.status === "Nonaktif" ? " (Nonaktif)" : ""}</option>)}
                </select>
              </div>
              <div><label>Tujuan</label><input required value={form.tujuan} onChange={(e) => setForm({ ...form, tujuan: e.target.value })} placeholder="cth. Surabaya" /></div>
              <div><label>Tanggal Berangkat</label><input type="date" required value={form.tanggal_berangkat} onChange={(e) => setForm({ ...form, tanggal_berangkat: e.target.value })} /></div>
              <div><label>Tanggal Kembali</label><input type="date" required value={form.tanggal_kembali} onChange={(e) => setForm({ ...form, tanggal_kembali: e.target.value })} /></div>
              <div><label>Biaya Transport (Rp)</label><input type="number" min={0} value={form.biaya_transport} onChange={(e) => setForm({ ...form, biaya_transport: Number(e.target.value) })} /></div>
              <div><label>Biaya Penginapan (Rp)</label><input type="number" min={0} value={form.biaya_penginapan} onChange={(e) => setForm({ ...form, biaya_penginapan: Number(e.target.value) })} /></div>
              <div><label>Uang Harian (Rp / hari)</label><input type="number" min={0} value={form.uang_harian} onChange={(e) => setForm({ ...form, uang_harian: Number(e.target.value) })} /></div>
              <div><label>Total Biaya (otomatis)</label>
                <div style={{ padding: "10px 0", fontWeight: 800 }}>
                  {rupiah(totalPratinjau)} {hari > 0 ? <span style={{ fontWeight: 600 }}>• {hari} hari</span> : null}
                </div>
              </div>
              <div className="full"><label>Keperluan</label><textarea rows={3} required value={form.keperluan} onChange={(e) => setForm({ ...form, keperluan: e.target.value })} /></div>
            </div>
            <div className="rowflex" style={{ marginTop: 14 }}>
              <button className="btn" type="submit">Kirim Pengajuan</button>
              <button className="btn ghost" type="button" onClick={() => setShowForm(false)}>Batal</button>
            </div>
          </form>
        </div>
      )}

      <div className="card">
        <div className="toolbar">
          <div>
            <label>Filter Status</label>
            <select value={status} onChange={(e) => setStatus(e.target.value)}>
              <option value="">Semua Status</option>
              <option>Menunggu</option><option>Disetujui</option><option>Ditolak</option>
            </select>
          </div>
        </div>
        {list.length === 0 ? <div className="empty">Tidak ada pengajuan pada filter ini.</div> : (
          <div style={{ overflowX: "auto" }}>
            <table>
              <thead><tr><th>Karyawan</th><th>Tujuan</th><th>Keperluan</th><th>Perjalanan</th><th>Rincian Biaya</th><th>Total</th><th>Status</th><th>Lampiran</th>{!isKaryawan && <th>Aksi</th>}</tr></thead>
              <tbody>
                {list.map((p) => {
                  const jumlahLampiran = lampiran[p.id];
                  return (
                  <tr key={p.id}>
                    <td><b>{p.karyawan_nama || `#${p.karyawan_id}`}</b><br /><span style={{ fontSize: 12 }}>{p.divisi || "—"}{p.jabatan ? ` • ${p.jabatan}` : ""}</span></td>
                    <td>{p.tujuan}</td><td>{p.keperluan}</td>
                    <td>{p.tanggal_berangkat} s/d {p.tanggal_kembali}<br /><span style={{ fontSize: 12 }}>{p.jumlah_hari} hari</span></td>
                    <td style={{ fontSize: 12.5 }}>
                      Transport: {rupiah(p.biaya_transport)}<br />
                      Penginapan: {rupiah(p.biaya_penginapan)}<br />
                      Harian: {rupiah(p.uang_harian)} x {p.jumlah_hari}
                    </td>
                    <td><b>{rupiah(p.total_biaya)}</b></td>
                    <td><span className={`chip ${p.status === "Disetujui" ? "disetujui" : p.status === "Ditolak" ? "ditolak" : "menunggu"}`}>{p.status_label || p.status}</span></td>
                    <td>
                      <div>📎 {jumlahLampiran === undefined ? "…" : `${jumlahLampiran} lampiran`}</div>
                      <div className="rowflex" style={{ marginTop: 6 }}>
                        <button className="btn small mustard" onClick={() => setPanelId((x) => (x === p.id ? null : p.id))}>
                          {panelId === p.id ? "Tutup Dokumen" : "Dokumen"}
                        </button>
                      </div>
                    </td>
                    {!isKaryawan && (
                      <td>
                        <div className="rowflex">
                          <button className="btn small olive" disabled={p.status !== "Menunggu"} onClick={() => putuskan(p.id, "Disetujui")}>Setujui</button>
                          <button className="btn small brick" disabled={p.status === "Ditolak"} onClick={() => putuskan(p.id, "Ditolak")}>Tolak</button>
                        </div>
                      </td>
                    )}
                  </tr>
                  );
                })}
              </tbody>
            </table>
          </div>
        )}
        {isKaryawan && <p style={{ fontSize: 13 }}>Peran Karyawan hanya dapat melihat & mengajukan perjalanan dinas; persetujuan dilakukan Admin HR / Manajer.</p>}
      </div>

      {panelId !== null && (() => {
        const terpilih = list.find((p) => p.id === panelId);
        return (
          <div style={{ marginTop: 18 }}>
            <h2 style={{ marginBottom: 0 }}>
              Lampiran — {terpilih ? `${terpilih.karyawan_nama || `#${terpilih.karyawan_id ?? ""}`} • ${terpilih.tujuan} (${terpilih.tanggal_berangkat} s/d ${terpilih.tanggal_kembali})` : `Pengajuan #${panelId}`}
            </h2>
            <DokumenPanel
              key={panelId}
              pemilikTipe="DINAS"
              pemilikId={panelId}
              kategoriList={KATEGORI_DINAS}
              bisaUnggah={!!user}
              bisaArsip={isAdminHR}
              onBerubah={() => { load(); }}
            />
          </div>
        );
      })()}
    </AppShell>
  );
}
