"use client";
import { useCallback, useEffect, useState } from "react";
import AppShell, { PageHead, ErrorBox } from "@/components/AppShell";
import { api, asList, errMsg, rupiah, type Karyawan, type Pesangon, type PesangonHitung, type ReferensiPesangon } from "@/lib/api";
import { useAuth } from "@/store/auth";

/** Pesangon PP 35/2021: kalkulator interaktif (pratinjau dari
 *  server) + catatan perhitungan bersnapshot. Referensi pita masa
 *  kerja & pengali alasan adalah DATA yang ditampilkan apa adanya. */
export default function PesangonPage() {
  const user = useAuth((s) => s.user);
  const canManage = user?.peran === "Admin HR" || user?.peran === "Manajer";
  const [ref, setRef] = useState<ReferensiPesangon | null>(null);
  const [karyawan, setKaryawan] = useState<Karyawan[]>([]);
  const [daftar, setDaftar] = useState<Pesangon[]>([]);
  const [form, setForm] = useState({ karyawan_id: 0, tanggal_phk: "", alasan_kode: "", penggantian_hak: 0, keterangan: "" });
  const [hasil, setHasil] = useState<PesangonHitung | null>(null);
  const [error, setError] = useState("");
  const [notice, setNotice] = useState("");

  const load = useCallback(async () => {
    try {
      setRef((await api.get("/pesangon/referensi")) as ReferensiPesangon);
      setKaryawan(asList<Karyawan>(await api.get("/karyawan")));
      setDaftar(asList<Pesangon>(await api.get("/pesangon")));
      setError("");
    } catch (e) { setError(errMsg(e)); }
  }, []);
  useEffect(() => { load(); }, [load]);
  useEffect(() => {
    setForm((f) => (f.karyawan_id ? f : { ...f, karyawan_id: karyawan[0]?.id ?? 0, alasan_kode: f.alasan_kode || (ref?.alasan[0]?.kode ?? "") }));
  }, [karyawan, ref]);

  async function hitung(e: React.FormEvent) {
    e.preventDefault();
    try {
      const h = (await api.post("/pesangon/hitung", form)) as PesangonHitung;
      setHasil(h);
      setError("");
    } catch (err) { setError(errMsg(err)); setHasil(null); }
  }
  async function simpan() {
    try {
      await api.post("/pesangon", form);
      setNotice("Catatan pesangon tersimpan (status RENCANA) dengan snapshot perhitungan.");
      setHasil(null);
      load();
    } catch (err) { setError(errMsg(err)); }
  }
  async function status(id: number, s: string) {
    try { await api.put(`/pesangon/${id}/status`, { status: s }); load(); }
    catch (err) { setError(errMsg(err)); }
  }
  const labelBand = (min: number, max: number | null) => max == null ? `≥ ${min} bulan` : min === max ? `${min} bulan` : `${min}–${max} bulan`;

  return (
    <AppShell>
      <PageHead title="Pesangon — Kalkulator & Catatan PHK" sub="Berdasarkan PP 35/2021 Pasal 40: uang pesangon (1–9 bulan upah) × pengali alasan + UPMK (2–10 bulan upah) × pengali + penggantian hak. Referensi ringkas — verifikasi konsultan hukum sebelum pembayaran nyata." />
      <ErrorBox error={error} />
      {notice && <div className="notice">✅ {notice}</div>}

      {canManage && (
        <div className="card" style={{ marginBottom: 18 }}>
          <h2 style={{ marginTop: 0 }}>Kalkulator Pesangon</h2>
          <form onSubmit={hitung}>
            <div className="formgrid">
              <div><label>Karyawan</label>
                <select value={form.karyawan_id} onChange={(e) => setForm({ ...form, karyawan_id: Number(e.target.value) })}>
                  {karyawan.map((k) => <option key={k.id} value={k.id}>{k.nama} — {k.divisi} (masuk {k.tanggal_masuk})</option>)}
                </select>
              </div>
              <div><label>Tanggal PHK</label><input type="date" required value={form.tanggal_phk} onChange={(e) => setForm({ ...form, tanggal_phk: e.target.value })} /></div>
              <div><label>Alasan PHK (PP 35/2021)</label>
                <select value={form.alasan_kode} onChange={(e) => setForm({ ...form, alasan_kode: e.target.value })}>
                  {ref?.alasan.filter((a) => a.aktif).map((a) => <option key={a.kode} value={a.kode}>{a.nama} (pesangon ×{a.pengali_pesangon}, UPMK ×{a.pengali_upmk})</option>)}
                </select>
              </div>
              <div><label>Penggantian Hak (Rp, manual)</label><input type="number" min={0} value={form.penggantian_hak} onChange={(e) => setForm({ ...form, penggantian_hak: Number(e.target.value) })} /></div>
              <div><label>Keterangan</label><input value={form.keterangan} onChange={(e) => setForm({ ...form, keterangan: e.target.value })} /></div>
            </div>
            <div className="rowflex" style={{ marginTop: 12 }}>
              <button className="btn" type="submit">Hitung</button>
              {hasil && <button className="btn olive" type="button" onClick={simpan}>Simpan sebagai Catatan (RENCANA)</button>}
            </div>
          </form>
          {hasil && (
            <div style={{ overflowX: "auto", marginTop: 14 }}>
              <table>
                <tbody>
                  <tr><td>Masa kerja</td><td><b>{hasil.masa_kerja_bulan} bulan</b></td><td>Upah sebulan</td><td><b>{rupiah(hasil.upah_sebulan)}</b></td></tr>
                  <tr><td>Uang pesangon</td><td>{hasil.bulan_pesangon} bulan × {hasil.pengali_pesangon}</td><td colSpan={2}><b>{rupiah(hasil.nominal_pesangon)}</b></td></tr>
                  <tr><td>UPMK</td><td>{hasil.bulan_upmk} bulan × {hasil.pengali_upmk}</td><td colSpan={2}><b>{rupiah(hasil.nominal_upmk)}</b></td></tr>
                  <tr><td>Penggantian hak</td><td>manual</td><td colSpan={2}><b>{rupiah(hasil.penggantian_hak)}</b></td></tr>
                  <tr><td><b>Total</b></td><td></td><td colSpan={2}><b>{rupiah(hasil.total)}</b></td></tr>
                </tbody>
              </table>
            </div>
          )}
        </div>
      )}

      <div className="card" style={{ marginBottom: 18 }}>
        <h2 style={{ marginTop: 0 }}>Catatan Pesangon</h2>
        {daftar.length === 0 ? <div className="empty">Belum ada catatan pesangon.</div> : (
          <div style={{ overflowX: "auto" }}>
            <table>
              <thead><tr><th>Karyawan</th><th>Tgl PHK</th><th>Alasan</th><th>Masa Kerja</th><th>Pesangon</th><th>UPMK</th><th>Penggantian Hak</th><th>Total</th><th>Status</th>{canManage && <th>Aksi</th>}</tr></thead>
              <tbody>
                {daftar.map((p) => (
                  <tr key={p.id}>
                    <td><b>{p.karyawan_nama}</b></td><td>{p.tanggal_phk}</td><td>{p.alasan_nama}</td>
                    <td>{p.masa_kerja_bulan} bln</td><td>{rupiah(p.nominal_pesangon)}</td><td>{rupiah(p.nominal_upmk)}</td>
                    <td>{rupiah(p.penggantian_hak)}</td><td><b>{rupiah(p.total)}</b></td>
                    <td><span className={`chip ${p.status === "TERBAYAR" ? "disetujui" : "menunggu"}`}>{p.status}</span></td>
                    {canManage && <td>{p.status === "RENCANA"
                      ? <button className="btn small olive" onClick={() => status(p.id, "TERBAYAR")}>Tandai Terbayar</button>
                      : <button className="btn small brick" onClick={() => status(p.id, "RENCANA")}>Kembalikan Rencana</button>}</td>}
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        )}
      </div>

      {ref && (
        <div className="card">
          <h2 style={{ marginTop: 0 }}>Referensi PP 35/2021 (data)</h2>
          <div className="formgrid">
            <div>
              <h3 style={{ marginTop: 0 }}>Tabel Uang Pesangon — Pasal 40 ayat (2)</h3>
              <table><thead><tr><th>Masa Kerja</th><th>Upah</th></tr></thead>
                <tbody>{ref.band_pesangon.map((b) => <tr key={b.id}><td>{labelBand(b.min_bulan, b.max_bulan)}</td><td>{b.jumlah_bulan} bulan</td></tr>)}</tbody></table>
            </div>
            <div>
              <h3 style={{ marginTop: 0 }}>Tabel UPMK — Pasal 40 ayat (3)</h3>
              <table><thead><tr><th>Masa Kerja</th><th>Upah</th></tr></thead>
                <tbody>{ref.band_upmk.map((b) => <tr key={b.id}><td>{labelBand(b.min_bulan, b.max_bulan)}</td><td>{b.jumlah_bulan} bulan</td></tr>)}</tbody></table>
            </div>
          </div>
          <h3>Pengali per Alasan PHK</h3>
          <div style={{ overflowX: "auto" }}>
            <table><thead><tr><th>Alasan</th><th>Pesangon</th><th>UPMK</th><th>Dasar</th></tr></thead>
              <tbody>{ref.alasan.map((a) => <tr key={a.id}><td>{a.nama}</td><td>×{a.pengali_pesangon}</td><td>×{a.pengali_upmk}</td><td>{a.keterangan || "—"}</td></tr>)}</tbody></table>
          </div>
        </div>
      )}
    </AppShell>
  );
}
