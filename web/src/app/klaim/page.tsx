"use client";
import { useCallback, useEffect, useState } from "react";
import AppShell, { PageHead, ErrorBox } from "@/components/AppShell";
import DokumenPanel from "@/components/DokumenPanel";
import { api, asList, errMsg, rupiah, KATEGORI_KLAIM, type Kasbon, type KategoriKlaim, type Karyawan, type Klaim } from "@/lib/api";
import { useAuth } from "@/store/auth";

export default function KlaimPage() {
  const user = useAuth((s) => s.user);
  const peran = user?.peran || "";
  const isKaryawan = peran === "Karyawan";
  const bisaKelola = peran === "Admin HR" || peran === "Manajer";
  const [tab, setTab] = useState<"klaim" | "kasbon">("klaim");
  const [klaim, setKlaim] = useState<Klaim[]>([]);
  const [kasbon, setKasbon] = useState<Kasbon[]>([]);
  const [kategori, setKategori] = useState<KategoriKlaim[]>([]);
  const [karyawan, setKaryawan] = useState<Karyawan[]>([]);
  const [error, setError] = useState("");
  const [notice, setNotice] = useState("");
  const [klaimBuka, setKlaimBuka] = useState<Klaim | null>(null);
  const [formKlaim, setFormKlaim] = useState({ karyawan_id: 0, kategori_id: 0, tanggal: "", nominal: 0, keterangan: "" });
  const [formKasbon, setFormKasbon] = useState({ karyawan_id: 0, tanggal: "", nominal: 0, cicilan_per_bulan: 0, keterangan: "" });
  const [kategoriBaru, setKategoriBaru] = useState("");

  const load = useCallback(async () => {
    try {
      setKlaim(asList<Klaim>(await api.get("/klaim")));
      setKasbon(asList<Kasbon>(await api.get("/kasbon")));
      setKategori(asList<KategoriKlaim>(await api.get("/kategori-klaim")));
      if (!isKaryawan) setKaryawan(asList<Karyawan>(await api.get("/karyawan")));
      setError("");
    } catch (e) { setError(errMsg(e)); }
  }, [isKaryawan]);
  useEffect(() => { load(); }, [load]);

  useEffect(() => {
    if (isKaryawan && user?.karyawan_id) {
      setFormKlaim((f) => ({ ...f, karyawan_id: user.karyawan_id || 0 }));
    }
  }, [isKaryawan, user?.karyawan_id]);

  async function ajukanKlaim(e: React.FormEvent) {
    e.preventDefault();
    try {
      await api.post("/klaim", {
        karyawan_id: formKlaim.karyawan_id, kategori_id: formKlaim.kategori_id,
        tanggal: formKlaim.tanggal, nominal: Number(formKlaim.nominal),
        keterangan: formKlaim.keterangan || undefined,
      });
      setNotice("Klaim diajukan."); setFormKlaim({ karyawan_id: isKaryawan ? (user?.karyawan_id || 0) : 0, kategori_id: 0, tanggal: "", nominal: 0, keterangan: "" }); load();
    } catch (err) { setError(errMsg(err)); }
  }

  async function putuskanKlaim(k: Klaim, status: "Disetujui" | "Ditolak" | "Dibatalkan") {
    try { await api.put(`/klaim/${k.id}/status`, { status }); setNotice(`Klaim #${k.id}: ${status}.`); load(); }
    catch (err) { setError(errMsg(err)); }
  }

  async function buatKasbon(e: React.FormEvent) {
    e.preventDefault();
    try {
      await api.post("/kasbon", {
        karyawan_id: formKasbon.karyawan_id, tanggal: formKasbon.tanggal,
        nominal: Number(formKasbon.nominal), cicilan_per_bulan: Number(formKasbon.cicilan_per_bulan),
        keterangan: formKasbon.keterangan || undefined,
      });
      setNotice("Kasbon dibuat."); setFormKasbon({ karyawan_id: 0, tanggal: "", nominal: 0, cicilan_per_bulan: 0, keterangan: "" }); load();
    } catch (err) { setError(errMsg(err)); }
  }

  async function batalkanKasbon(k: Kasbon) {
    if (!window.confirm(`Batalkan kasbon #${k.id} untuk ${k.karyawan_nama}? Hanya bisa bila belum ada pembayaran.`)) return;
    try { await api.post(`/kasbon/${k.id}/batalkan`, {}); setNotice("Kasbon dibatalkan."); load(); }
    catch (err) { setError(errMsg(err)); }
  }

  async function tambahKategori(e: React.FormEvent) {
    e.preventDefault();
    try {
      await api.post("/kategori-klaim", { nama: kategoriBaru });
      setNotice(`Kategori "${kategoriBaru}" ditambahkan.`); setKategoriBaru(""); load();
    } catch (err) { setError(errMsg(err)); }
  }

  async function toggleKategori(k: KategoriKlaim) {
    try {
      await api.put(`/kategori-klaim/${k.id}/status`, { aktif: !k.aktif });
      setNotice(`Kategori "${k.nama}" ${k.aktif ? "dinonaktifkan" : "diaktifkan kembali"}.`); load();
    } catch (err) { setError(errMsg(err)); }
  }

  // Ubah kasbon AKTIF: hanya cicilan & keterangan (kontrak backend
  // KasbonUpdateInput; nominal/tanggal tidak berubah setelah dibuat).
  const [editKasbon, setEditKasbon] = useState<Kasbon | null>(null);
  const [formEditKasbon, setFormEditKasbon] = useState({ cicilan_per_bulan: 0, keterangan: "" });
  function bukaEditKasbon(k: Kasbon) {
    setEditKasbon(k);
    setFormEditKasbon({ cicilan_per_bulan: k.cicilan_per_bulan, keterangan: k.keterangan || "" });
    setTab("kasbon");
  }
  async function simpanEditKasbon(e: React.FormEvent) {
    e.preventDefault();
    if (!editKasbon) return;
    try {
      await api.put(`/kasbon/${editKasbon.id}`, {
        cicilan_per_bulan: Number(formEditKasbon.cicilan_per_bulan),
        keterangan: formEditKasbon.keterangan || undefined,
      });
      setNotice(`Kasbon #${editKasbon.id} diperbarui.`); setEditKasbon(null); load();
    } catch (err) { setError(errMsg(err)); }
  }

  const menunggu = (s: string) => s === "MENUNGGU_ATASAN" || s === "MENUNGGU_HR";

  return (
    <AppShell>
      <PageHead title="Klaim & Kasbon" sub="Reimbursement karyawan (persetujuan berjenjang, masuk payroll sebagai penghasilan non-kena pajak) dan kasbon (potongan cicilan otomatis di payroll)." />
      <ErrorBox error={error} />
      {notice && <div className="notice">✅ {notice}</div>}

      <div className="rowflex" style={{ marginBottom: 14 }}>
        <button className={`btn ${tab === "klaim" ? "" : "ghost"}`} onClick={() => setTab("klaim")}>Klaim</button>
        <button className={`btn ${tab === "kasbon" ? "" : "ghost"}`} onClick={() => setTab("kasbon")}>Kasbon</button>
      </div>

      {tab === "klaim" && (
        <>
          <div className="card" style={{ marginBottom: 18 }}>
            <h2 style={{ marginTop: 0 }}>Ajukan Klaim</h2>
            <form onSubmit={ajukanKlaim}>
              <div className="formgrid">
                {!isKaryawan && (
                  <div><label>Karyawan</label>
                    <select required value={formKlaim.karyawan_id || ""} onChange={(e) => setFormKlaim({ ...formKlaim, karyawan_id: Number(e.target.value) })}>
                      <option value="">— Pilih karyawan —</option>
                      {karyawan.filter((k) => k.status === "Aktif").map((k) => <option key={k.id} value={k.id}>{k.nama} ({k.divisi})</option>)}
                    </select>
                  </div>
                )}
                <div><label>Kategori</label>
                  <select required value={formKlaim.kategori_id || ""} onChange={(e) => setFormKlaim({ ...formKlaim, kategori_id: Number(e.target.value) })}>
                    <option value="">— Pilih kategori —</option>
                    {kategori.filter((k) => k.aktif).map((k) => <option key={k.id} value={k.id}>{k.nama}</option>)}
                  </select>
                </div>
                <div><label>Tanggal Pengeluaran</label><input type="date" required value={formKlaim.tanggal} onChange={(e) => setFormKlaim({ ...formKlaim, tanggal: e.target.value })} /></div>
                <div><label>Nominal (Rp)</label><input type="number" min={1} required value={formKlaim.nominal || ""} onChange={(e) => setFormKlaim({ ...formKlaim, nominal: Number(e.target.value) })} /></div>
                <div><label>Keterangan</label><input value={formKlaim.keterangan} onChange={(e) => setFormKlaim({ ...formKlaim, keterangan: e.target.value })} /></div>
              </div>
              <div className="rowflex" style={{ marginTop: 12 }}><button className="btn" type="submit">Ajukan Klaim</button></div>
            </form>
            {peran === "Admin HR" && (
              <form onSubmit={tambahKategori} style={{ marginTop: 14 }}>
                <div className="rowflex">
                  <input placeholder="Kategori klaim baru…" value={kategoriBaru} onChange={(e) => setKategoriBaru(e.target.value)} required style={{ maxWidth: 280 }} />
                  <button className="btn small mustard" type="submit">+ Kategori</button>
                </div>
              </form>
            )}
            {peran === "Admin HR" && kategori.length > 0 && (
              <div style={{ marginTop: 12 }}>
                <div style={{ fontSize: 13, fontWeight: 700, marginBottom: 6 }}>Kelola Kategori</div>
                <div className="rowflex" style={{ flexWrap: "wrap", gap: 8 }}>
                  {kategori.map((k) => (
                    <span key={k.id} className={`chip ${k.aktif ? "aktif" : "nonaktif"}`}>
                      {k.nama} · {k.aktif ? "Aktif" : "Nonaktif"}{" "}
                      <button className="btn small ghost" type="button" onClick={() => toggleKategori(k)}>{k.aktif ? "Nonaktifkan" : "Aktifkan"}</button>
                    </span>
                  ))}
                </div>
              </div>
            )}
          </div>

          <div className="card">
            <h2 style={{ marginTop: 0 }}>Daftar Klaim</h2>
            {klaim.length === 0 ? <div className="empty">Belum ada klaim.</div> : (
              <div style={{ overflowX: "auto" }}><table>
                <thead><tr><th>Karyawan</th><th>Kategori</th><th>Tanggal</th><th>Nominal</th><th>Status</th><th>Payroll</th><th>Aksi</th></tr></thead>
                <tbody>{klaim.map((k) => (
                  <tr key={k.id}>
                    <td><b>{k.karyawan_nama}</b><br /><span style={{ fontSize: 12 }}>{k.divisi}</span></td>
                    <td>{k.kategori}</td><td>{k.tanggal}</td><td>{rupiah(k.nominal)}</td>
                    <td><span className={`chip ${k.status === "Disetujui" ? "disetujui" : k.status === "Ditolak" || k.status === "Dibatalkan" ? "ditolak" : "menunggu"}`}>{k.status_label}</span></td>
                    <td>{k.masuk_payroll ? `Sudah (payroll #${k.payroll_id})` : "Belum"}</td>
                    <td><div className="rowflex">
                      <button className="btn small ghost" onClick={() => setKlaimBuka(klaimBuka?.id === k.id ? null : k)}>Lampiran</button>
                      {menunggu(k.status) && bisaKelola && <>
                        <button className="btn small olive" onClick={() => putuskanKlaim(k, "Disetujui")}>Setujui</button>
                        <button className="btn small brick" onClick={() => putuskanKlaim(k, "Ditolak")}>Tolak</button>
                      </>}
                      {menunggu(k.status) && (isKaryawan || bisaKelola) && <button className="btn small ghost" onClick={() => putuskanKlaim(k, "Dibatalkan")}>Batalkan</button>}
                    </div></td>
                  </tr>
                ))}</tbody>
              </table></div>
            )}
            {klaimBuka && (
              <DokumenPanel
                pemilikTipe="KLAIM"
                pemilikId={klaimBuka.id}
                kategoriList={KATEGORI_KLAIM}
                bisaUnggah
                bisaArsip={peran === "Admin HR"}
              />
            )}
          </div>
        </>
      )}

      {tab === "kasbon" && (
        <>
          {bisaKelola && (
            <div className="card" style={{ marginBottom: 18 }}>
              <h2 style={{ marginTop: 0 }}>Buat Kasbon</h2>
              <form onSubmit={buatKasbon}>
                <div className="formgrid">
                  <div><label>Karyawan</label>
                    <select required value={formKasbon.karyawan_id || ""} onChange={(e) => setFormKasbon({ ...formKasbon, karyawan_id: Number(e.target.value) })}>
                      <option value="">— Pilih karyawan —</option>
                      {karyawan.filter((k) => k.status === "Aktif").map((k) => <option key={k.id} value={k.id}>{k.nama} ({k.divisi})</option>)}
                    </select>
                  </div>
                  <div><label>Tanggal</label><input type="date" required value={formKasbon.tanggal} onChange={(e) => setFormKasbon({ ...formKasbon, tanggal: e.target.value })} /></div>
                  <div><label>Nominal (Rp)</label><input type="number" min={1} required value={formKasbon.nominal || ""} onChange={(e) => setFormKasbon({ ...formKasbon, nominal: Number(e.target.value) })} /></div>
                  <div><label>Cicilan per Bulan (Rp)</label><input type="number" min={1} required value={formKasbon.cicilan_per_bulan || ""} onChange={(e) => setFormKasbon({ ...formKasbon, cicilan_per_bulan: Number(e.target.value) })} /></div>
                  <div><label>Keterangan</label><input value={formKasbon.keterangan} onChange={(e) => setFormKasbon({ ...formKasbon, keterangan: e.target.value })} /></div>
                </div>
                <div className="rowflex" style={{ marginTop: 12 }}><button className="btn" type="submit">Buat Kasbon</button></div>
              </form>
            </div>
          )}
          {editKasbon && (
            <div className="card" style={{ marginBottom: 18 }}>
              <h2 style={{ marginTop: 0 }}>Ubah Kasbon #{editKasbon.id} — {editKasbon.karyawan_nama}</h2>
              <p style={{ fontSize: 13, marginTop: 0 }}>Hanya cicilan per bulan &amp; keterangan yang dapat diubah; cicilan tidak boleh melebihi sisa {rupiah(editKasbon.sisa)}.</p>
              <form onSubmit={simpanEditKasbon}>
                <div className="formgrid">
                  <div><label>Cicilan per Bulan (Rp)</label><input type="number" min={1} required value={formEditKasbon.cicilan_per_bulan || ""} onChange={(e) => setFormEditKasbon({ ...formEditKasbon, cicilan_per_bulan: Number(e.target.value) })} /></div>
                  <div><label>Keterangan</label><input value={formEditKasbon.keterangan} onChange={(e) => setFormEditKasbon({ ...formEditKasbon, keterangan: e.target.value })} /></div>
                </div>
                <div className="rowflex" style={{ marginTop: 12 }}>
                  <button className="btn" type="submit">Simpan Perubahan</button>
                  <button className="btn ghost" type="button" onClick={() => setEditKasbon(null)}>Batal</button>
                </div>
              </form>
            </div>
          )}
          <div className="card">
            <h2 style={{ marginTop: 0 }}>Daftar Kasbon</h2>
            {kasbon.length === 0 ? <div className="empty">Belum ada kasbon.</div> : (
              <div style={{ overflowX: "auto" }}><table>
                <thead><tr><th>Karyawan</th><th>Tanggal</th><th>Nominal</th><th>Cicilan/Bulan</th><th>Terbayar</th><th>Sisa</th><th>Status</th><th>Aksi</th></tr></thead>
                <tbody>{kasbon.map((k) => (
                  <tr key={k.id}>
                    <td><b>{k.karyawan_nama}</b><br /><span style={{ fontSize: 12 }}>{k.divisi}</span></td>
                    <td>{k.tanggal}</td><td>{rupiah(k.nominal)}</td><td>{rupiah(k.cicilan_per_bulan)}</td>
                    <td>{rupiah(k.total_terbayar)}</td><td><b>{rupiah(k.sisa)}</b></td>
                    <td><span className={`chip ${k.status === "AKTIF" ? "menunggu" : k.status === "LUNAS" ? "disetujui" : "nonaktif"}`}>{k.status}</span></td>
                    <td>{bisaKelola && k.status === "AKTIF" && <div className="rowflex"><button className="btn small ghost" onClick={() => bukaEditKasbon(k)}>Ubah Cicilan</button>{k.total_terbayar === 0 && <button className="btn small brick" onClick={() => batalkanKasbon(k)}>Batalkan</button>}</div>}</td>
                  </tr>
                ))}</tbody>
              </table></div>
            )}
            <p style={{ fontSize: 13 }}>Potongan kasbon terjadi otomatis saat generate payroll (sebesar cicilan atau sisa bila lebih kecil) dan tercatat sebagai pembayaran — generate ulang tidak menggandakan potongan.</p>
          </div>
        </>
      )}
    </AppShell>
  );
}
