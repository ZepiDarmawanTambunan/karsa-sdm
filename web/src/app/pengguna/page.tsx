"use client";
import { useCallback, useEffect, useState } from "react";
import AppShell, { PageHead, ErrorBox } from "@/components/AppShell";
import { api, asList, errMsg, type Karyawan, type Pengguna } from "@/lib/api";
import { useAuth } from "@/store/auth";

// Akun login di KARSA SDM TIDAK dibuat lewat register publik —
// hanya Admin HR yang membuat akun dari halaman ini (keputusan user:
// "Biar admin yang buat akun nya"). Akun juga tidak dihapus:
// dinonaktifkan, dan tokennya langsung mati.
const PERAN = ["Admin HR", "Manajer", "Karyawan"];

interface FormAkun {
  id?: number;
  nama: string;
  email: string;
  password: string;
  peran: string;
  karyawan_id: number | null;
}

const KOSONG: FormAkun = { nama: "", email: "", password: "", peran: "Karyawan", karyawan_id: null };

export default function PenggunaPage() {
  const user = useAuth((s) => s.user);
  const isAdminHR = (user?.peran || "") === "Admin HR";
  const [list, setList] = useState<Pengguna[]>([]);
  const [karyawan, setKaryawan] = useState<Karyawan[]>([]);
  const [error, setError] = useState("");
  const [notice, setNotice] = useState("");
  const [form, setForm] = useState<FormAkun | null>(null);
  const [resetId, setResetId] = useState<number | null>(null);
  const [sandiBaru, setSandiBaru] = useState("");
  // Ganti sandi sendiri
  const [sandiLama, setSandiLama] = useState("");
  const [sandiSaya, setSandiSaya] = useState("");
  const [noticeSandi, setNoticeSandi] = useState("");

  const load = useCallback(async () => {
    if (!isAdminHR) return;
    try {
      setList(asList<Pengguna>(await api.get("/pengguna")));
      setKaryawan(asList<Karyawan>(await api.get("/karyawan")));
      setError("");
    } catch (e) { setError(errMsg(e)); }
  }, [isAdminHR]);
  useEffect(() => { load(); }, [load]);

  async function simpan(e: React.FormEvent) {
    e.preventDefault();
    if (!form) return;
    if (!form.nama.trim()) { setError("Nama wajib diisi."); return; }
    if (!/^[^\s@]+@[^\s@]+\.[^\s@]+$/.test(form.email)) { setError("Format email tidak valid (contoh: nama@perusahaan.id)."); return; }
    if (!form.id && form.password.length < 8) { setError("Kata sandi awal minimal 8 karakter."); return; }
    const payload = {
      nama: form.nama, email: form.email, peran: form.peran,
      karyawan_id: form.karyawan_id,
      ...(form.id ? {} : { password: form.password }),
    };
    try {
      if (form.id) { await api.put(`/pengguna/${form.id}`, payload); setNotice(`Akun "${form.nama}" diperbarui.`); }
      else { await api.post("/pengguna", payload); setNotice(`Akun "${form.nama}" dibuat. Akun baru langsung bisa login.`); }
      setForm(null); load();
    } catch (err) { setError(errMsg(err)); }
  }

  async function ubahStatus(p: Pengguna, aktif: boolean) {
    if (!aktif) {
      const ok = window.confirm(
        `Nonaktifkan akun "${p.nama}" (${p.email})?\n\nAkun TIDAK dihapus: data & tautan karyawannya tetap ada dan bisa diaktifkan kembali kapan saja. ` +
        `Selama nonaktif, akun tidak bisa login dan token/sesi yang sedang beredar LANGSUNG mati.`);
      if (!ok) return;
    }
    try {
      await api.put(`/pengguna/${p.id}/status`, { aktif });
      setNotice(aktif ? `Akun "${p.nama}" diaktifkan kembali.` : `Akun "${p.nama}" dinonaktifkan. Tokennya langsung mati.`);
      load();
    } catch (err) { setError(errMsg(err)); }
  }

  async function simpanReset(e: React.FormEvent) {
    e.preventDefault();
    if (resetId == null) return;
    if (sandiBaru.length < 8) { setError("Kata sandi baru minimal 8 karakter."); return; }
    try {
      await api.put(`/pengguna/${resetId}/sandi`, { sandi_baru: sandiBaru });
      setNotice("Kata sandi akun berhasil direset. Sampaikan sandi baru ke pemilik akun secara aman.");
      setResetId(null); setSandiBaru("");
    } catch (err) { setError(errMsg(err)); }
  }

  async function gantiSandiSaya(e: React.FormEvent) {
    e.preventDefault();
    setNoticeSandi("");
    if (sandiSaya.length < 8) { setError("Kata sandi baru minimal 8 karakter."); return; }
    if (sandiSaya === sandiLama) { setError("Kata sandi baru harus berbeda dari kata sandi lama."); return; }
    try {
      await api.put("/auth/sandi", { sandi_lama: sandiLama, sandi_baru: sandiSaya });
      setNoticeSandi("Kata sandi Anda berhasil diganti.");
      setSandiLama(""); setSandiSaya(""); setError("");
    } catch (err) { setError(errMsg(err)); }
  }

  // Karyawan yang sudah tertaut ke akun LAIN tidak ditawarkan lagi.
  const tertautKeLain = new Set(list.filter((p) => p.karyawan_id != null && p.id !== form?.id).map((p) => p.karyawan_id as number));
  const pilihanKaryawan = karyawan.filter((k) => !tertautKeLain.has(k.id));

  return (
    <AppShell>
      <PageHead title="Pengguna" sub="Manajemen akun login KARSA SDM.">
        {isAdminHR && <button className="btn" onClick={() => setForm({ ...KOSONG })}>+ Buat Akun</button>}
      </PageHead>
      <ErrorBox error={error} />
      {notice && <div className="notice">✅ {notice}</div>}

      <div className="card" style={{ marginBottom: 18 }}>
        <h2 style={{ marginTop: 0 }}>Kata Sandi Saya</h2>
        <p style={{ marginTop: 0, fontSize: 14 }}>
          Ganti kata sandi akun Anda sendiri di sini. Bila lupa kata sandi, minta Admin HR meresetnya —
          reset oleh Admin adalah jalur pemulihan resmi karena email pemulihan belum tersambung.
        </p>
        {noticeSandi && <div className="notice">✅ {noticeSandi}</div>}
        <form onSubmit={gantiSandiSaya}>
          <div className="toolbar" style={{ marginBottom: 0 }}>
            <div>
              <label>Kata Sandi Lama</label>
              <input type="password" required value={sandiLama} onChange={(e) => setSandiLama(e.target.value)} autoComplete="current-password" />
            </div>
            <div>
              <label>Kata Sandi Baru (min. 8)</label>
              <input type="password" required value={sandiSaya} onChange={(e) => setSandiSaya(e.target.value)} autoComplete="new-password" />
            </div>
            <button className="btn mustard" type="submit">Ganti Kata Sandi</button>
          </div>
        </form>
      </div>

      {!isAdminHR ? (
        <div className="card">
          <h2 style={{ marginTop: 0 }}>Khusus Admin HR</h2>
          <p style={{ marginBottom: 0 }}>
            Daftar & pengelolaan akun hanya dapat dilihat dan dilakukan oleh Admin HR.
            Akun di KARSA SDM tidak dibuat lewat pendaftaran mandiri — Admin HR yang membuatkannya dari halaman ini.
          </p>
        </div>
      ) : (
        <div className="card">
          <h2 style={{ marginTop: 0 }}>Daftar Akun</h2>
          {list.length === 0 ? <div className="empty">Belum ada akun.</div> : (
            <div style={{ overflowX: "auto" }}>
              <table>
                <thead><tr><th>Nama</th><th>Email</th><th>Peran</th><th>Karyawan Tertaut</th><th>Status</th><th>Aksi</th></tr></thead>
                <tbody>
                  {list.map((p) => (
                    <tr key={p.id}>
                      <td><b>{p.nama}</b></td><td>{p.email}</td><td>{p.peran}</td>
                      <td>{p.karyawan_nama || <span style={{ opacity: 0.6 }}>— tidak tertaut —</span>}</td>
                      <td><span className={`chip ${p.aktif ? "aktif" : "nonaktif"}`}>{p.aktif ? "Aktif" : "Nonaktif"}</span></td>
                      <td>
                        <div className="rowflex">
                          <button className="btn small mustard" onClick={() => setForm({ id: p.id, nama: p.nama, email: p.email, password: "", peran: p.peran, karyawan_id: p.karyawan_id })}>Edit</button>
                          <button className="btn small" onClick={() => { setResetId(p.id); setSandiBaru(""); }}>Reset Sandi</button>
                          {p.aktif
                            ? <button className="btn small brick" onClick={() => ubahStatus(p, false)}>Nonaktifkan</button>
                            : <button className="btn small olive" onClick={() => ubahStatus(p, true)}>Aktifkan</button>}
                        </div>
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          )}
          <p style={{ fontSize: 13, marginBottom: 0 }}>
            Akun tidak pernah dihapus — yang berelasi dinonaktifkan agar riwayat & tautannya tetap utuh.
            Admin tidak dapat menonaktifkan akunnya sendiri, dan Admin HR aktif terakhir dilindungi dari penonaktifan/penurunan peran (anti terkunci total).
          </p>
        </div>
      )}

      {form && (
        <div className="modal-bg" role="dialog" aria-modal="true">
          <div className="modal">
            <h2 style={{ marginTop: 0 }}>{form.id ? "Edit Akun" : "Buat Akun Baru"}</h2>
            <form onSubmit={simpan}>
              <div className="formgrid">
                <div className="full"><label>Nama Lengkap</label><input required value={form.nama} onChange={(e) => setForm({ ...form, nama: e.target.value })} /></div>
                <div><label>Email Login</label><input type="email" required value={form.email} onChange={(e) => setForm({ ...form, email: e.target.value })} /></div>
                <div><label>Peran</label>
                  <select value={form.peran} onChange={(e) => setForm({ ...form, peran: e.target.value })}>
                    {PERAN.map((r) => <option key={r}>{r}</option>)}
                  </select>
                </div>
                {!form.id && (
                  <div className="full"><label>Kata Sandi Awal (min. 8 karakter)</label>
                    <input type="password" required value={form.password} onChange={(e) => setForm({ ...form, password: e.target.value })} autoComplete="new-password" />
                  </div>
                )}
                <div className="full"><label>Tautkan ke Karyawan (opsional)</label>
                  <select value={form.karyawan_id == null ? "" : String(form.karyawan_id)}
                    onChange={(e) => setForm({ ...form, karyawan_id: e.target.value === "" ? null : Number(e.target.value) })}>
                    <option value="">— tidak tertaut —</option>
                    {pilihanKaryawan.map((k) => <option key={k.id} value={k.id}>{k.nama} — {k.divisi} ({k.email})</option>)}
                  </select>
                </div>
              </div>
              <div className="rowflex" style={{ marginTop: 16 }}>
                <button className="btn" type="submit">Simpan</button>
                <button className="btn ghost" type="button" onClick={() => setForm(null)}>Batal</button>
              </div>
            </form>
          </div>
        </div>
      )}

      {resetId != null && (
        <div className="modal-bg" role="dialog" aria-modal="true">
          <div className="modal">
            <h2 style={{ marginTop: 0 }}>Reset Kata Sandi</h2>
            <p style={{ fontSize: 14 }}>
              Akun: <b>{list.find((p) => p.id === resetId)?.nama}</b>. Sandi lama langsung tidak berlaku setelah disimpan.
            </p>
            <form onSubmit={simpanReset}>
              <div>
                <label>Kata Sandi Baru (min. 8 karakter)</label>
                <input type="password" required value={sandiBaru} onChange={(e) => setSandiBaru(e.target.value)} autoComplete="new-password" />
              </div>
              <div className="rowflex" style={{ marginTop: 16 }}>
                <button className="btn" type="submit">Simpan Sandi Baru</button>
                <button className="btn ghost" type="button" onClick={() => setResetId(null)}>Batal</button>
              </div>
            </form>
          </div>
        </div>
      )}
    </AppShell>
  );
}
