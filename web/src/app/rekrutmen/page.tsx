"use client";
import { useCallback, useEffect, useState } from "react";
import AppShell, { PageHead, ErrorBox } from "@/components/AppShell";
import { api, asList, errMsg, type Kandidat, type Lowongan } from "@/lib/api";

const TAHAP = ["Melamar", "Screening", "Wawancara", "Offering", "Diterima", "Ditolak"];

export default function RekrutmenPage() {
  const [lowongan, setLowongan] = useState<Lowongan[]>([]);
  const [kandidat, setKandidat] = useState<Kandidat[]>([]);
  const [error, setError] = useState("");
  const [notice, setNotice] = useState("");
  const [showForm, setShowForm] = useState(false);
  const [form, setForm] = useState({ nama: "", email: "", telepon: "", lowongan_id: 0 });

  const load = useCallback(async () => {
    try {
      setLowongan(asList<Lowongan>(await api.get("/lowongan")));
      setKandidat(asList<Kandidat>(await api.get("/kandidat")));
      setError("");
    } catch (e) { setError(errMsg(e)); }
  }, []);
  useEffect(() => { load(); }, [load]);

  async function pindah(k: Kandidat, tahap: string) {
    try { await api.put(`/kandidat/${k.id}/tahap`, { tahap }); setNotice(`${k.nama} dipindah ke tahap ${tahap}.`); load(); }
    catch (e) { setError(errMsg(e)); }
  }
  function majukan(k: Kandidat) {
    const idx = TAHAP.indexOf(k.tahap);
    // Dari tahap terakhir non-final, Majukan menuju "Diterima"; Ditolak tidak bisa dimajukan
    if (idx < 0 || k.tahap === "Ditolak" || k.tahap === "Diterima") return;
    pindah(k, TAHAP[idx + 1]);
  }
  async function tambah(e: React.FormEvent) {
    e.preventDefault();
    try {
      await api.post("/kandidat", { nama: form.nama, email: form.email, telepon: form.telepon, lowongan_id: Number(form.lowongan_id) || (lowongan[0]?.id ?? 0), tahap: "Melamar" });
      setNotice("Kandidat baru ditambahkan ke tahap Melamar.");
      setForm({ nama: "", email: "", telepon: "", lowongan_id: 0 }); setShowForm(false); load();
    } catch (err) { setError(errMsg(err)); }
  }

  return (
    <AppShell>
      <PageHead title="Rekrutmen" sub="Lowongan aktif dan papan pipeline kandidat.">
        <button className="btn" onClick={() => setShowForm(!showForm)}>+ Tambah Kandidat</button>
      </PageHead>
      <ErrorBox error={error} />
      {notice && <div className="notice">✅ {notice}</div>}

      <div className="grid stats" style={{ marginBottom: 18 }}>
        {lowongan.length === 0 ? (
          <div className="card"><b>Lowongan</b><div className="empty">Belum ada lowongan aktif.</div></div>
        ) : lowongan.map((l) => (
          <div className="card stat" key={l.id}>
            <div className="ico">📌</div>
            <div style={{ fontFamily: "Fraunces, Georgia, serif", fontSize: 20, fontWeight: 900 }}>{l.posisi || l.judul || `Lowongan #${l.id}`}</div>
            <div className="lbl">{l.divisi || ""} {l.status ? `• ${l.status}` : ""}</div>
            {typeof (l.jumlah_kandidat ?? l.jumlah_pelamar) === "number" && <div style={{ fontSize: 13 }}>{l.jumlah_kandidat ?? l.jumlah_pelamar} kandidat</div>}
          </div>
        ))}
      </div>

      {showForm && (
        <div className="card" style={{ marginBottom: 18 }}>
          <h2 style={{ marginTop: 0 }}>Tambah Kandidat</h2>
          <form onSubmit={tambah}>
            <div className="formgrid">
              <div><label>Nama</label><input required value={form.nama} onChange={(e) => setForm({ ...form, nama: e.target.value })} /></div>
              <div><label>Lowongan Dilamar</label><select required value={form.lowongan_id || (lowongan[0]?.id ?? 0)} onChange={(e) => setForm({ ...form, lowongan_id: Number(e.target.value) })}>{lowongan.map((l) => <option key={l.id} value={l.id}>{l.posisi || l.judul || `Lowongan #${l.id}`}</option>)}</select></div>
              <div><label>Email</label><input type="email" required value={form.email} onChange={(e) => setForm({ ...form, email: e.target.value })} /></div>
              <div><label>Telepon</label><input value={form.telepon} onChange={(e) => setForm({ ...form, telepon: e.target.value })} /></div>
            </div>
            <div className="rowflex" style={{ marginTop: 14 }}>
              <button className="btn" type="submit">Simpan Kandidat</button>
              <button className="btn ghost" type="button" onClick={() => setShowForm(false)}>Batal</button>
            </div>
          </form>
        </div>
      )}

      <div className="pipeline">
        {TAHAP.map((t) => {
          const items = kandidat.filter((k) => k.tahap === t);
          return (
            <div className="pipe-col" key={t}>
              <h3>{t} <span className="chip default">{items.length}</span></h3>
              {items.length === 0 && <div style={{ fontSize: 13, opacity: 0.7 }}>Kosong</div>}
              {items.map((k) => (
                <div className="cand" key={k.id}>
                  <b>{k.nama}</b>
                  <div>{k.posisi || "—"}</div>
                  {k.email && <div style={{ opacity: 0.8 }}>{k.email}</div>}
                  <div className="rowflex" style={{ marginTop: 8 }}>
                    {k.tahap !== "Diterima" && k.tahap !== "Ditolak" && (
                      <button className="btn small" onClick={() => majukan(k)}>Majukan →</button>
                    )}
                  </div>
                  <label style={{ marginTop: 8 }}>Pindah ke tahap</label>
                  <select value={k.tahap} onChange={(e) => pindah(k, e.target.value)}>
                    {TAHAP.map((x) => <option key={x}>{x}</option>)}
                  </select>
                </div>
              ))}
            </div>
          );
        })}
      </div>
    </AppShell>
  );
}
