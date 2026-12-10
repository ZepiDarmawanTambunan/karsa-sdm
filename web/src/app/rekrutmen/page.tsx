"use client";
import { useCallback, useEffect, useState } from "react";
import AppShell, { PageHead, ErrorBox } from "@/components/AppShell";
import DokumenPanel from "@/components/DokumenPanel";
import { api, asList, errMsg, KATEGORI_KANDIDAT, type Dokumen, type Kandidat, type Lowongan } from "@/lib/api";
import { useAuth } from "@/store/auth";

const TAHAP = ["Melamar", "Screening", "Wawancara", "Offering", "Diterima", "Ditolak"];

/**
 * Penanda CV per kandidat: memuat daftar dokumen kandidat itu sendiri
 * (GET /kandidat/:id/dokumen) dan menampilkan "CV ✓" bila ada dokumen
 * berkategori CV. Kegagalan muat ditampilkan terbuka, bukan didiamkan.
 */
function PenandaCv({ kandidatId, refreshKey }: { kandidatId: number; refreshKey: number }) {
  const [adaCv, setAdaCv] = useState<boolean | null>(null);
  const [gagal, setGagal] = useState("");
  useEffect(() => {
    let batal = false;
    (async () => {
      try {
        const docs = asList<Dokumen>(await api.get(`/kandidat/${kandidatId}/dokumen`));
        if (!batal) { setAdaCv(docs.some((d) => d.kategori === "CV")); setGagal(""); }
      } catch (e) {
        if (!batal) { setAdaCv(null); setGagal(errMsg(e)); }
      }
    })();
    return () => { batal = true; };
  }, [kandidatId, refreshKey]);
  if (gagal) return <div style={{ fontSize: 12, marginTop: 6 }}>⚠️ Dokumen gagal dimuat: {gagal}</div>;
  if (adaCv === null) return <div style={{ fontSize: 12, marginTop: 6, opacity: 0.7 }}>Memeriksa CV…</div>;
  return (
    <div style={{ marginTop: 6 }}>
      {adaCv
        ? <span className="chip aktif">CV ✓</span>
        : <span className="chip menunggu">Belum ada CV</span>}
    </div>
  );
}

export default function RekrutmenPage() {
  const user = useAuth((s) => s.user);
  const isAdminHR = (user?.peran || "") === "Admin HR";
  const bisaUnggahDokumen = isAdminHR || (user?.peran || "") === "Manajer";
  // Kelola lowongan & kandidat: Admin HR / Manajer (backend 403 selain itu).
  const bisaKelola = bisaUnggahDokumen;
  const [showFormLowongan, setShowFormLowongan] = useState(false);
  const [editLowonganId, setEditLowonganId] = useState<number | null>(null);
  const [formLowongan, setFormLowongan] = useState({ posisi: "", divisi: "", penempatan: "", status: "Aktif" });
  const [lowongan, setLowongan] = useState<Lowongan[]>([]);
  const [kandidat, setKandidat] = useState<Kandidat[]>([]);
  const [error, setError] = useState("");
  const [notice, setNotice] = useState("");
  const [showForm, setShowForm] = useState(false);
  const [panelKandidat, setPanelKandidat] = useState<Kandidat | null>(null);
  const [refreshDok, setRefreshDok] = useState(0);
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
  function bukaBuatLowongan() {
    setEditLowonganId(null);
    setFormLowongan({ posisi: "", divisi: "", penempatan: "", status: "Aktif" });
    setShowFormLowongan(true);
  }
  function bukaUbahLowongan(l: Lowongan) {
    setEditLowonganId(l.id);
    setFormLowongan({ posisi: l.posisi || l.judul || "", divisi: l.divisi || "", penempatan: l.penempatan || "", status: l.status || "Aktif" });
    setShowFormLowongan(true);
  }
  async function simpanLowongan(e: React.FormEvent) {
    e.preventDefault();
    try {
      const body = { posisi: formLowongan.posisi, divisi: formLowongan.divisi, penempatan: formLowongan.penempatan || null, status: formLowongan.status };
      if (editLowonganId) { await api.put(`/lowongan/${editLowonganId}`, body); setNotice(`Lowongan "${formLowongan.posisi}" diperbarui.`); }
      else { await api.post("/lowongan", body); setNotice(`Lowongan "${formLowongan.posisi}" dibuat.`); }
      setShowFormLowongan(false); setEditLowonganId(null);
      setFormLowongan({ posisi: "", divisi: "", penempatan: "", status: "Aktif" });
      load();
    } catch (err) { setError(errMsg(err)); }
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
        {bisaKelola && <button className="btn ghost" onClick={bukaBuatLowongan}>+ Buat Lowongan</button>}
        {bisaKelola && <button className="btn" onClick={() => setShowForm(!showForm)}>+ Tambah Kandidat</button>}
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
            {bisaKelola && <div style={{ marginTop: 8 }}><button className="btn small ghost" onClick={() => bukaUbahLowongan(l)}>Ubah</button></div>}
          </div>
        ))}
      </div>

      {showFormLowongan && (
        <div className="card" style={{ marginBottom: 18 }}>
          <h2 style={{ marginTop: 0 }}>{editLowonganId ? "Ubah Lowongan" : "Buat Lowongan"}</h2>
          <form onSubmit={simpanLowongan}>
            <div className="formgrid">
              <div><label>Posisi</label><input required value={formLowongan.posisi} onChange={(e) => setFormLowongan({ ...formLowongan, posisi: e.target.value })} /></div>
              <div><label>Divisi</label><input required value={formLowongan.divisi} onChange={(e) => setFormLowongan({ ...formLowongan, divisi: e.target.value })} /></div>
              <div><label>Penempatan</label><input value={formLowongan.penempatan} onChange={(e) => setFormLowongan({ ...formLowongan, penempatan: e.target.value })} /></div>
              <div><label>Status</label><select value={formLowongan.status} onChange={(e) => setFormLowongan({ ...formLowongan, status: e.target.value })}><option value="Aktif">Aktif</option><option value="Ditutup">Ditutup</option></select></div>
            </div>
            <div className="rowflex" style={{ marginTop: 14 }}>
              <button className="btn" type="submit">{editLowonganId ? "Simpan Perubahan" : "Buat Lowongan"}</button>
              <button className="btn ghost" type="button" onClick={() => { setShowFormLowongan(false); setEditLowonganId(null); }}>Batal</button>
            </div>
          </form>
        </div>
      )}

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
                  <PenandaCv kandidatId={k.id} refreshKey={refreshDok} />
                  <div className="rowflex" style={{ marginTop: 8 }}>
                    {k.tahap !== "Diterima" && k.tahap !== "Ditolak" && (
                      <button className="btn small" onClick={() => majukan(k)}>Majukan →</button>
                    )}
                    <button
                      className="btn small mustard"
                      onClick={() => setPanelKandidat((p) => (p?.id === k.id ? null : k))}
                    >
                      {panelKandidat?.id === k.id ? "Tutup Dokumen" : "Dokumen/CV"}
                    </button>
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

      {panelKandidat && (
        <div style={{ marginTop: 18 }}>
          <h2 style={{ marginBottom: 0 }}>Dokumen — {panelKandidat.nama}</h2>
          <DokumenPanel
            key={panelKandidat.id}
            pemilikTipe="KANDIDAT"
            pemilikId={panelKandidat.id}
            kategoriList={KATEGORI_KANDIDAT}
            bisaUnggah={bisaUnggahDokumen}
            bisaArsip={isAdminHR}
            onBerubah={() => setRefreshDok((n) => n + 1)}
          />
        </div>
      )}
    </AppShell>
  );
}
