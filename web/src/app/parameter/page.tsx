"use client";
import { useCallback, useEffect, useState } from "react";
import AppShell, { PageHead, ErrorBox } from "@/components/AppShell";
import { api, asList, errMsg, rupiah, type ParameterItem, type ReferensiPajak } from "@/lib/api";
import { useAuth } from "@/store/auth";

const LABEL_KELOMPOK: Record<string, string> = {
  BPJS_KESEHATAN: "BPJS Kesehatan",
  BPJS_KETENAGAKERJAAN: "BPJS Ketenagakerjaan",
  PAJAK: "Pajak (PPh 21)",
  LEMBUR: "Lembur",
  LAINNYA: "Lainnya",
};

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
            <div><label>Nilai Baru</label><input required value={form.nilai} onChange={(e) => setForm({ ...form, nilai: e.target.value })} /></div>
            <div><label>Berlaku Mulai</label><input type="date" value={form.berlaku_mulai} onChange={(e) => setForm({ ...form, berlaku_mulai: e.target.value })} /></div>
            <div className="full"><label>Alasan (wajib)</label><textarea rows={3} required value={form.alasan} onChange={(e) => setForm({ ...form, alasan: e.target.value })} /></div>
          </div>
          <div className="rowflex" style={{ marginTop: 16 }}><button className="btn" type="submit">Simpan</button><button className="btn ghost" type="button" onClick={() => setEdit(null)}>Batal</button></div></form>
        </div></div>
      )}
    </AppShell>
  );
}
