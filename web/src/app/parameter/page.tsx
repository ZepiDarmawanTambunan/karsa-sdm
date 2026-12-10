"use client";
import { useCallback, useEffect, useState } from "react";
import AppShell, { PageHead, ErrorBox } from "@/components/AppShell";
import { api, asList, errMsg, rupiah, type Cabang, type ParameterItem, type ReferensiPajak, type UpahMinimum } from "@/lib/api";
import { useAuth } from "@/store/auth";

const LABEL_KELOMPOK: Record<string, string> = {
  BPJS_KESEHATAN: "BPJS Kesehatan",
  BPJS_KETENAGAKERJAAN: "BPJS Ketenagakerjaan",
  PAJAK: "Pajak (PPh 21)",
  LEMBUR: "Lembur",
  LAINNYA: "Lainnya",
};


/** Master data cabang (migrasi 018) — CRUD Admin HR. Cabang hanya
 *  label lokasi kerja: TIDAK ada isolasi data antar cabang. */
function CabangSection({ onError, onNotice }: { onError: (m: string) => void; onNotice: (m: string) => void }) {
  const [rows, setRows] = useState<Cabang[]>([]);
  const [edit, setEdit] = useState<Partial<Cabang> | null>(null);
  const load = useCallback(async () => {
    try { setRows(asList<Cabang>(await api.get("/cabang"))); } catch (e) { onError(errMsg(e)); }
  }, [onError]);
  useEffect(() => { load(); }, [load]);
  async function simpan(e: React.FormEvent) {
    e.preventDefault();
    if (!edit) return;
    try {
      if (edit.id) await api.put(`/cabang/${edit.id}`, { nama: edit.nama, kota: edit.kota, alamat: edit.alamat || null });
      else await api.post("/cabang", { nama: edit.nama, kota: edit.kota, alamat: edit.alamat || null });
      onNotice("Cabang tersimpan.");
      setEdit(null);
      load();
    } catch (err) { onError(errMsg(err)); }
  }
  async function aktif(c: Cabang, a: boolean) {
    try { await api.put(`/cabang/${c.id}/status`, { aktif: a }); load(); }
    catch (err) { onError(errMsg(err)); }
  }
  return (
    <div className="card" style={{ marginBottom: 18 }}>
      <div className="pagehead" style={{ marginBottom: 8 }}>
        <div>
          <h2 style={{ margin: 0 }}>Cabang</h2>
          <p style={{ margin: "4px 0 0", fontSize: 14 }}>Master data lokasi kerja. Cabang hanya label pengelompokan — <b>tidak ada isolasi data</b> antar cabang dan semua peran tetap melihat semuanya (bukan multi-tenant).</p>
        </div>
        <button className="btn" onClick={() => setEdit({ nama: "", kota: "", alamat: "" })}>+ Cabang Baru</button>
      </div>
      {rows.length === 0 ? <div className="empty">Belum ada cabang.</div> : (
        <div style={{ overflowX: "auto" }}>
          <table>
            <thead><tr><th>Nama</th><th>Kota</th><th>Alamat</th><th>Status</th><th>Aksi</th></tr></thead>
            <tbody>
              {rows.map((c) => (
                <tr key={c.id}>
                  <td><b>{c.nama}</b></td><td>{c.kota}</td><td>{c.alamat || "—"}</td>
                  <td><span className={`chip ${c.aktif ? "aktif" : "nonaktif"}`}>{c.aktif ? "Aktif" : "Nonaktif"}</span></td>
                  <td>
                    <div className="rowflex">
                      <button className="btn small mustard" onClick={() => setEdit({ ...c })}>Edit</button>
                      {c.aktif
                        ? <button className="btn small brick" onClick={() => aktif(c, false)}>Nonaktifkan</button>
                        : <button className="btn small olive" onClick={() => aktif(c, true)}>Aktifkan</button>}
                    </div>
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}
      {edit && (
        <form onSubmit={simpan} style={{ marginTop: 14 }}>
          <div className="formgrid">
            <div><label>Nama Cabang</label><input required value={edit.nama || ""} onChange={(e) => setEdit({ ...edit, nama: e.target.value })} /></div>
            <div><label>Kota</label><input required value={edit.kota || ""} onChange={(e) => setEdit({ ...edit, kota: e.target.value })} /></div>
            <div><label>Alamat</label><input value={edit.alamat || ""} onChange={(e) => setEdit({ ...edit, alamat: e.target.value })} /></div>
          </div>
          <div className="rowflex" style={{ marginTop: 12 }}>
            <button className="btn" type="submit">Simpan Cabang</button>
            <button className="btn ghost" type="button" onClick={() => setEdit(null)}>Batal</button>
          </div>
        </form>
      )}
    </div>
  );
}

function UpahMinimumSection({ onError, onNotice }: { onError: (m: string) => void; onNotice: (m: string) => void }) {
  const [rows, setRows] = useState<UpahMinimum[]>([]);
  const [edit, setEdit] = useState<Partial<UpahMinimum> | null>(null);
  const load = useCallback(async () => {
    try { setRows(asList<UpahMinimum>(await api.get("/upah-minimum"))); } catch (e) { onError(errMsg(e)); }
  }, [onError]);
  useEffect(() => { load(); }, [load]);
  async function simpan(e: React.FormEvent) {
    e.preventDefault();
    if (!edit) return;
    const payload = {
      provinsi: (edit.provinsi || "").trim(),
      kabupaten_kota: (edit.kabupaten_kota || "").trim() || null,
      tahun: Number(edit.tahun || 0), nilai: Number(edit.nilai || 0),
    };
    try {
      if (edit.id) { await api.put(`/upah-minimum/${edit.id}`, payload); onNotice("Upah minimum diperbarui."); }
      else { await api.post("/upah-minimum", payload); onNotice("Upah minimum ditambahkan."); }
      setEdit(null); load();
    } catch (err) { onError(errMsg(err)); }
  }
  async function ubahStatus(r: UpahMinimum) {
    try { await api.put(`/upah-minimum/${r.id}/status`, { aktif: !r.aktif }); load(); }
    catch (err) { onError(errMsg(err)); }
  }
  return (
    <div className="card" style={{ marginBottom: 18 }}>
      <h2 style={{ marginTop: 0 }}>Upah Minimum (UMP/UMK)</h2>
      <p style={{ fontSize: 13 }}>Master data upah minimum per wilayah & tahun. Karyawan dengan gaji pokok di bawah nilai yang cocok (UMK kabupaten/kota didahulukan, fallback UMP provinsi) ditandai di daftar karyawan & dashboard. Angka seed 2026 terverifikasi dari sumber resmi/kompilasi Kemnaker — lihat README.</p>
      {rows.length === 0 ? <div className="empty">Belum ada data upah minimum.</div> : (
        <div style={{ overflowX: "auto" }}><table>
          <thead><tr><th>Provinsi</th><th>Kabupaten/Kota</th><th>Tahun</th><th>Nilai</th><th>Status</th><th>Aksi</th></tr></thead>
          <tbody>{rows.map((r) => <tr key={r.id}><td><b>{r.provinsi}</b></td><td>{r.kabupaten_kota || "— (UMP provinsi)"}</td><td>{r.tahun}</td><td>{rupiah(r.nilai)}</td><td><span className={`chip ${r.aktif ? "aktif" : "nonaktif"}`}>{r.aktif ? "Aktif" : "Nonaktif"}</span></td><td><div className="rowflex"><button className="btn small mustard" onClick={() => setEdit({ ...r })}>Edit</button><button className="btn small brick" onClick={() => ubahStatus(r)}>{r.aktif ? "Nonaktifkan" : "Aktifkan"}</button></div></td></tr>)}</tbody>
        </table></div>
      )}
      <div className="rowflex" style={{ marginTop: 10 }}>
        <button className="btn small" onClick={() => setEdit({ provinsi: "", kabupaten_kota: "", tahun: new Date().getFullYear(), nilai: 0 })}>+ Tambah Upah Minimum</button>
      </div>
      {edit && (
        <form onSubmit={simpan} style={{ marginTop: 12 }}>
          <div className="formgrid">
            <div><label>Provinsi</label><input required value={edit.provinsi || ""} onChange={(e) => setEdit({ ...edit, provinsi: e.target.value })} /></div>
            <div><label>Kabupaten/Kota (kosong = UMP)</label><input value={edit.kabupaten_kota || ""} onChange={(e) => setEdit({ ...edit, kabupaten_kota: e.target.value })} /></div>
            <div><label>Tahun</label><input type="number" required value={edit.tahun ?? ""} onChange={(e) => setEdit({ ...edit, tahun: Number(e.target.value) })} /></div>
            <div><label>Nilai (Rp/bulan)</label><input type="number" min={1} required value={edit.nilai ?? ""} onChange={(e) => setEdit({ ...edit, nilai: Number(e.target.value) })} /></div>
          </div>
          <div className="rowflex" style={{ marginTop: 10 }}>
            <button className="btn small" type="submit">Simpan</button>
            <button className="btn small ghost" type="button" onClick={() => setEdit(null)}>Batal</button>
          </div>
        </form>
      )}
    </div>
  );
}

export default function ParameterPage() {
  const user = useAuth((s) => s.user);
  const isAdminHR = (user?.peran || "") === "Admin HR";
  const [list, setList] = useState<ParameterItem[]>([]);
  const [riwayat, setRiwayat] = useState<ParameterItem[]>([]);
  const [referensi, setReferensi] = useState<ReferensiPajak | null>(null);
  const [error, setError] = useState("");
  const [notice, setNotice] = useState("");
  const [edit, setEdit] = useState<ParameterItem | null>(null);
  const [form, setForm] = useState({ nilai: "", berlaku_mulai: "", alasan: "" });

  const load = useCallback(async () => {
    if (!isAdminHR) return;
    try {
      setList(asList<ParameterItem>(await api.get("/parameter")));
      setRiwayat(asList<ParameterItem>(await api.get("/parameter/riwayat")));
      try { setReferensi(await api.get<ReferensiPajak>("/parameter/referensi")); } catch { setReferensi(null); }
      setError("");
    } catch (e) { setError(errMsg(e)); }
  }, [isAdminHR]);
  useEffect(() => { load(); }, [load]);

  async function simpan(e: React.FormEvent) {
    e.preventDefault();
    if (!edit) return;
    if (!form.alasan.trim()) { setError("Alasan perubahan wajib diisi."); return; }
    try {
      await api.put(`/parameter/${encodeURIComponent(edit.kunci)}`, {
        nilai: form.nilai,
        berlaku_mulai: form.berlaku_mulai || undefined,
        alasan: form.alasan,
      });
      setNotice(`Parameter "${edit.label}" diperbarui.`); setEdit(null); load();
    } catch (err) { setError(errMsg(err)); }
  }

  async function kembaliRegulasi(p: ParameterItem) {
    if (!p.nilai_regulasi) return;
    if (!window.confirm(`Kembalikan "${p.label}" ke nilai regulasi (${p.nilai_regulasi} ${p.satuan})?`)) return;
    try {
      await api.put(`/parameter/${encodeURIComponent(p.kunci)}`, { nilai: p.nilai_regulasi, alasan: "Kembali ke nilai regulasi" });
      setNotice(`Parameter "${p.label}" dikembalikan ke nilai regulasi.`); load();
    } catch (err) { setError(errMsg(err)); }
  }

  if (!isAdminHR) {
    return (
      <AppShell>
        <PageHead title="Parameter Sistem" sub="Pengaturan parameter payroll & regulasi." />
        <div className="card"><div className="empty">Halaman ini hanya dapat diakses oleh Admin HR. Peran Anda saat ini: <b>{user?.peran || "—"}</b>.</div></div>
      </AppShell>
    );
  }

  const kelompokList = Array.from(new Set(list.map((p) => p.kelompok)));

  return (
    <AppShell>
      <PageHead title="Parameter Sistem" sub="Semua persen & angka payroll dapat diatur di sini. Nilai bawaan mengikuti regulasi; perubahan yang menyimpang ditandai dan tercatat." />
      <ErrorBox error={error} />
      {notice && <div className="notice">✅ {notice}</div>}

      {kelompokList.map((kel) => (
        <div className="card" key={kel} style={{ marginBottom: 18 }}>
          <h2 style={{ marginTop: 0 }}>{LABEL_KELOMPOK[kel] || kel}</h2>
          <div style={{ overflowX: "auto" }}>
            <table>
              <thead><tr><th>Parameter</th><th>Nilai</th><th>Jenis</th><th>Berlaku Mulai</th><th>Diubah Oleh</th><th>Aksi</th></tr></thead>
              <tbody>
                {list.filter((p) => p.kelompok === kel).map((p) => (
                  <tr key={p.id}>
                    <td><b>{p.label}</b><br /><span style={{ fontSize: 12 }}>{p.kunci}</span>
                      {p.menyimpang_regulasi && (
                        <div style={{ marginTop: 6, background: "#FDE8D8", border: "2px solid #E85D26", borderRadius: 10, padding: "6px 9px", fontSize: 12.5, fontWeight: 700 }}>
                          ⚠️ Menyimpang dari regulasi: {p.nilai_regulasi} {p.satuan}{p.sumber_regulasi ? ` — ${p.sumber_regulasi}` : ""}
                        </div>
                      )}
                    </td>
                    <td><b>{p.nilai} {p.satuan}</b></td>
                    <td><span className={`chip ${p.jenis === "REGULASI" ? "disetujui" : "menunggu"}`}>{p.jenis === "REGULASI" ? "REGULASI" : "KEBIJAKAN"}</span></td>
                    <td>{p.berlaku_mulai}</td><td>{p.diubah_oleh_nama || "—"}</td>
                    <td><div className="rowflex">
                      <button className="btn small mustard" onClick={() => { setEdit(p); setForm({ nilai: p.nilai, berlaku_mulai: "", alasan: "" }); }}>Ubah</button>
                      {p.menyimpang_regulasi && p.nilai_regulasi && <button className="btn small olive" onClick={() => kembaliRegulasi(p)}>Kembalikan ke Regulasi</button>}
                    </div></td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        </div>
      ))}
      {list.length === 0 && <div className="card"><div className="empty">Belum ada parameter.</div></div>}

      {referensi && (
        <div className="card" style={{ marginBottom: 18 }}>
          <h2 style={{ marginTop: 0 }}>Referensi Pajak</h2>
          <h3>PTKP (Penghasilan Tidak Kena Pajak)</h3>
          <div style={{ overflowX: "auto" }}><table>
            <thead><tr><th>Status PTKP</th><th>Nilai Tahunan</th><th>Kategori TER</th></tr></thead>
            <tbody>{referensi.ptkp.map((r) => <tr key={r.status_ptkp}><td><b>{r.status_ptkp}</b></td><td>{rupiah(r.nilai_tahunan ?? r.nilai)}</td><td>{r.kategori_ter}</td></tr>)}</tbody>
          </table></div>
          <h3>Lapisan Pasal 17</h3>
          <div style={{ overflowX: "auto" }}><table>
            <thead><tr><th>Batas Bawah</th><th>Batas Atas</th><th>Tarif</th></tr></thead>
            <tbody>{referensi.pasal17.map((r, i) => <tr key={i}><td>{rupiah(r.batas_bawah)}</td><td>{r.batas_atas == null ? "Tanpa batas" : rupiah(r.batas_atas)}</td><td>{r.tarif_persen}%</td></tr>)}</tbody>
          </table></div>
          <h3>Tarif Efektif Rata-rata (TER) — Ringkas per Kategori</h3>
          <div style={{ overflowX: "auto" }}><table>
            <thead><tr><th>Kategori</th><th>Batas Bawah</th><th>Batas Atas</th><th>Tarif</th></tr></thead>
            <tbody>{referensi.ter.map((r, i) => <tr key={i}><td><b>{r.kategori}</b></td><td>{rupiah(r.batas_bawah)}</td><td>{r.batas_atas == null ? "Tanpa batas" : rupiah(r.batas_atas)}</td><td>{r.tarif_persen}%</td></tr>)}</tbody>
          </table></div>
        </div>
      )}

      <CabangSection onError={setError} onNotice={setNotice} />
      <UpahMinimumSection onError={setError} onNotice={setNotice} />

      <div className="card">
        <h2 style={{ marginTop: 0 }}>Riwayat Perubahan Parameter</h2>
        {riwayat.length === 0 ? <div className="empty">Belum ada riwayat perubahan.</div> : (
          <div style={{ overflowX: "auto" }}><table>
            <thead><tr><th>Kunci</th><th>Nilai</th><th>Berlaku Mulai</th><th>Diubah Oleh</th><th>Alasan</th></tr></thead>
            <tbody>{riwayat.slice(0, 20).map((r) => <tr key={r.id}><td>{r.kunci}</td><td>{r.nilai} {r.satuan}</td><td>{r.berlaku_mulai}</td><td>{r.diubah_oleh_nama || "—"}</td><td>{r.alasan || "—"}</td></tr>)}</tbody>
          </table></div>
        )}
      </div>

      {edit && (
        <div className="modal-bg" role="dialog" aria-modal="true"><div className="modal">
          <h2 style={{ marginTop: 0 }}>Ubah Parameter — {edit.label}</h2>
          <p style={{ fontSize: 13 }}>Kunci: <b>{edit.kunci}</b> • Satuan: {edit.satuan}{edit.nilai_regulasi ? ` • Regulasi: ${edit.nilai_regulasi} ${edit.satuan}` : ""}{edit.min_sah != null || edit.maks_sah != null ? ` • Rentang sah: ${edit.min_sah ?? "—"} s/d ${edit.maks_sah ?? "—"}` : ""}</p>
          <form onSubmit={simpan}><div className="formgrid">
            <div><label>Nilai Baru</label>{edit.kunci === "lembur.mode" ? (
              <select required value={form.nilai} onChange={(e) => setForm({ ...form, nilai: e.target.value })}>
                <option value="PERINTAH">PERINTAH — wajib perintah lembur (SPL)</option>
                <option value="PENGAJUAN">PENGAJUAN — pengajuan karyawan</option>
                <option value="HIBRIDA">HIBRIDA — perintah opsional</option>
              </select>
            ) : (
              <input required value={form.nilai} onChange={(e) => setForm({ ...form, nilai: e.target.value })} />
            )}</div>
            <div><label>Berlaku Mulai</label><input type="date" value={form.berlaku_mulai} onChange={(e) => setForm({ ...form, berlaku_mulai: e.target.value })} /></div>
            <div className="full"><label>Alasan (wajib)</label><textarea rows={3} required value={form.alasan} onChange={(e) => setForm({ ...form, alasan: e.target.value })} /></div>
          </div>
          <div className="rowflex" style={{ marginTop: 16 }}><button className="btn" type="submit">Simpan</button><button className="btn ghost" type="button" onClick={() => setEdit(null)}>Batal</button></div></form>
        </div></div>
      )}
    </AppShell>
  );
}
