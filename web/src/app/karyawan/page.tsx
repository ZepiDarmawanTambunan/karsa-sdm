"use client";
import { useCallback, useEffect, useRef, useState } from "react";
import AppShell, { PageHead, ErrorBox } from "@/components/AppShell";
import DokumenPanel from "@/components/DokumenPanel";
import { api, asList, downloadWithAuth, errMsg, rupiah, KATEGORI_KARYAWAN, type ImporHasil, type Karyawan, type KomponenGaji, type PenugasanKomponen, type Cabang, type Pelatihan, type PeringatanUmk, type RiwayatKarier, type SuratPeringatan } from "@/lib/api";
import { useAuth } from "@/store/auth";

// Status karyawan adalah ENUM domain tetap (bukan data) — daftar divisi
// TIDAK lagi hardcode: dimuat dinamis dari GET /karyawan/divisi (distinct
// divisi yang benar-benar ada di tabel karyawan).
const STATUS = ["Aktif", "Cuti", "Nonaktif"];
const STATUS_PTKP = ["TK/0","TK/1","TK/2","TK/3","K/0","K/1","K/2","K/3"];
const EMPTY: Partial<Karyawan> = { nama: "", email: "", telepon: "", divisi: "", jabatan: "", status: "Aktif", tanggal_masuk: "", gaji_pokok: 0, status_ptkp: "TK/0", npwp: "", kelas_risiko_jkk: 1, ikut_bpjs_kes: true, ikut_bpjs_tk: true, nama_bank: "", rekening_bank: "", atasan_id: null, jenis_kelamin: "", provinsi: "", kabupaten_kota: "" };
const JENIS_KARIER = ["MUTASI", "PROMOSI", "DEMOSI", "PERUBAHAN_JABATAN", "PERUBAHAN_GAJI", "LAINNYA"];

function KomponenKaryawanPanel({ karyawanId }: { karyawanId: number }) {
  const [penugasan, setPenugasan] = useState<PenugasanKomponen[]>([]);
  const [komponen, setKomponen] = useState<KomponenGaji[]>([]);
  const [pilih, setPilih] = useState(0);
  const [persenOverride, setPersenOverride] = useState("");
  const [nominalOverride, setNominalOverride] = useState("");
  const [err, setErr] = useState("");
  const [catatan, setCatatan] = useState("");
  const load = useCallback(async () => {
    try {
      setPenugasan(asList<PenugasanKomponen>(await api.get(`/karyawan/${karyawanId}/komponen`)));
      const ks = asList<KomponenGaji>(await api.get("/komponen-gaji"));
      setKomponen(ks);
      setPilih((v) => v || (ks[0]?.id ?? 0));
    } catch (e) { setErr(errMsg(e)); }
  }, [karyawanId]);
  useEffect(() => { load(); }, [load]);
  async function tugaskan(ev: React.FormEvent) {
    ev.preventDefault();
    if (!pilih) { setErr("Pilih komponen gaji dulu."); return; }
    try {
      await api.post(`/karyawan/${karyawanId}/komponen`, {
        komponen_id: pilih,
        nilai_persen_override: persenOverride === "" ? undefined : Number(persenOverride),
        nilai_nominal_override: nominalOverride === "" ? undefined : Number(nominalOverride),
      });
      setCatatan("Komponen ditugaskan."); setPersenOverride(""); setNominalOverride(""); load();
    } catch (e) { setErr(errMsg(e)); }
  }
  async function nonaktifkanPenugasan(id: number) {
    try { await api.put(`/komponen-gaji/penugasan/${id}/status`, { aktif: false }); setCatatan("Penugasan dinonaktifkan."); load(); }
    catch (e) { setErr(errMsg(e)); }
  }
  async function aktifkanPenugasan(id: number) {
    try { await api.put(`/komponen-gaji/penugasan/${id}/status`, { aktif: true }); setCatatan("Penugasan diaktifkan kembali."); load(); }
    catch (e) { setErr(errMsg(e)); }
  }
  // Form EDIT definisi komponen (PUT /komponen-gaji/:id): semua
  // field definisi termasuk status aktif, validasi sama seperti
  // buat baru di server.
  const [editDef, setEditDef] = useState<KomponenGaji | null>(null);
  async function simpanEditDef(ev: React.FormEvent) {
    ev.preventDefault();
    if (!editDef) return;
    try {
      await api.put(`/komponen-gaji/${editDef.id}`, {
        nama: editDef.nama, jenis: editDef.jenis, basis: editDef.basis,
        nilai_persen: editDef.nilai_persen ?? undefined,
        nilai_nominal: editDef.nilai_nominal ?? undefined,
        kena_pajak: editDef.kena_pajak, masuk_dasar_bpjs: editDef.masuk_dasar_bpjs,
        tetap: editDef.tetap, aktif: editDef.aktif,
      });
      setCatatan(`Definisi komponen "${editDef.nama}" diperbarui.`); setEditDef(null); load();
    } catch (e) { setErr(errMsg(e)); }
  }
  return (
    <div style={{ marginTop: 22, borderTop: "3px solid #3B2314", paddingTop: 16 }}>
      <h3 style={{ marginTop: 0 }}>Komponen Gaji</h3>
      {err && <div className="banner">⚠️ {err}</div>}
      {catatan && <div className="notice">✅ {catatan}</div>}
      {penugasan.length === 0 ? <div className="empty">Belum ada komponen yang ditugaskan (selain komponen bawaan sistem bila ada).</div> : (
        <div style={{ overflowX: "auto" }}><table>
          <thead><tr><th>Komponen</th><th>Jenis</th><th>Nilai</th><th>Override</th><th>Kena Pajak</th><th>Dasar BPJS</th><th>Status</th><th>Aksi</th></tr></thead>
          <tbody>{penugasan.map((pg) => <tr key={pg.id}><td><b>{pg.komponen_nama}</b></td><td>{pg.jenis}</td><td>{pg.nilai_persen != null ? `${pg.nilai_persen}%` : pg.nilai_nominal != null ? rupiah(pg.nilai_nominal) : "—"}</td><td>{pg.nilai_persen_override != null ? `${pg.nilai_persen_override}%` : pg.nilai_nominal_override != null ? rupiah(pg.nilai_nominal_override) : "—"}</td><td>{pg.kena_pajak ? "Ya" : "Tidak"}</td><td>{pg.masuk_dasar_bpjs ? "Ya" : "Tidak"}</td><td><span className={`chip ${pg.aktif ? "aktif" : "nonaktif"}`}>{pg.aktif ? "Aktif" : "Nonaktif"}</span></td><td>{pg.aktif ? <button className="btn small brick" type="button" onClick={() => nonaktifkanPenugasan(pg.id)}>Nonaktifkan</button> : <button className="btn small olive" type="button" onClick={() => aktifkanPenugasan(pg.id)}>Aktifkan</button>}</td></tr>)}</tbody>
        </table></div>
      )}
      <form onSubmit={tugaskan}>
        <div className="formgrid" style={{ marginTop: 12 }}>
          <div><label>Komponen Gaji</label><select value={pilih} onChange={(e) => setPilih(Number(e.target.value))}>{komponen.map((k) => <option key={k.id} value={k.id}>{k.nama} ({k.jenis}){k.aktif ? "" : " — Nonaktif"}</option>)}</select></div>
          <div><label>Nilai Persen Override (%)</label><input type="number" step="0.01" value={persenOverride} onChange={(e) => setPersenOverride(e.target.value)} placeholder="Opsional" /></div>
          <div><label>Nilai Nominal Override (Rp)</label><input type="number" value={nominalOverride} onChange={(e) => setNominalOverride(e.target.value)} placeholder="Opsional" /></div>
        </div>
        <div className="rowflex" style={{ marginTop: 12 }}><button className="btn small" type="submit">Tugaskan Komponen</button></div>
      </form>
      <details style={{ marginTop: 12 }}>
        <summary style={{ fontWeight: 800, cursor: "pointer" }}>Kelola Definisi Komponen Gaji</summary>
        <div style={{ overflowX: "auto", marginTop: 10 }}><table>
          <thead><tr><th>Nama</th><th>Jenis</th><th>Basis</th><th>Nilai</th><th>Status</th><th>Aksi</th></tr></thead>
          <tbody>{komponen.map((k) => <tr key={k.id}><td><b>{k.nama}</b></td><td>{k.jenis}</td><td>{k.basis}</td><td>{k.nilai_persen != null ? `${k.nilai_persen}%` : k.nilai_nominal != null ? rupiah(k.nilai_nominal) : "—"}</td><td><span className={`chip ${k.aktif ? "aktif" : "nonaktif"}`}>{k.aktif ? "Aktif" : "Nonaktif"}</span></td><td><div className="rowflex"><button className="btn small mustard" type="button" onClick={() => setEditDef({ ...k })}>Edit</button><button className="btn small brick" type="button" onClick={async () => { try { await api.put(`/komponen-gaji/${k.id}/status`, { aktif: !k.aktif }); load(); } catch (e) { setErr(errMsg(e)); } }}>{k.aktif ? "Nonaktifkan" : "Aktifkan"}</button></div></td></tr>)}</tbody>
        </table></div>
        {editDef && (
          <form onSubmit={simpanEditDef} style={{ marginTop: 12, border: "2px solid #3B2314", padding: 12 }}>
            <b>Edit Definisi: {editDef.nama}</b>
            <div className="formgrid" style={{ marginTop: 10 }}>
              <div><label>Nama</label><input required value={editDef.nama} onChange={(e) => setEditDef({ ...editDef, nama: e.target.value })} /></div>
              <div><label>Jenis</label><select value={editDef.jenis} onChange={(e) => setEditDef({ ...editDef, jenis: e.target.value })}><option value="PENGHASILAN">Penghasilan</option><option value="POTONGAN">Potongan</option></select></div>
              <div><label>Basis</label><select value={editDef.basis} onChange={(e) => setEditDef({ ...editDef, basis: e.target.value })}><option value="NOMINAL">Nominal</option><option value="PERSEN_POKOK">Persen Gaji Pokok</option><option value="PERSEN_BRUTO">Persen Bruto</option><option value="MANUAL">Manual</option><option value="OTOMATIS">Otomatis</option></select></div>
              <div><label>Nilai Persen (%)</label><input type="number" step="0.01" value={editDef.nilai_persen ?? ""} onChange={(e) => setEditDef({ ...editDef, nilai_persen: e.target.value === "" ? null : Number(e.target.value) })} /></div>
              <div><label>Nilai Nominal (Rp)</label><input type="number" value={editDef.nilai_nominal ?? ""} onChange={(e) => setEditDef({ ...editDef, nilai_nominal: e.target.value === "" ? null : Number(e.target.value) })} /></div>
              <div>
                <label style={{ display: "flex", gap: 8, alignItems: "center" }}><input type="checkbox" style={{ width: "auto" }} checked={editDef.kena_pajak} onChange={(e) => setEditDef({ ...editDef, kena_pajak: e.target.checked })} /> Kena Pajak</label>
                <label style={{ display: "flex", gap: 8, alignItems: "center" }}><input type="checkbox" style={{ width: "auto" }} checked={editDef.masuk_dasar_bpjs} onChange={(e) => setEditDef({ ...editDef, masuk_dasar_bpjs: e.target.checked })} /> Masuk Dasar BPJS</label>
                <label style={{ display: "flex", gap: 8, alignItems: "center" }}><input type="checkbox" style={{ width: "auto" }} checked={editDef.tetap} onChange={(e) => setEditDef({ ...editDef, tetap: e.target.checked })} /> Tetap</label>
                <label style={{ display: "flex", gap: 8, alignItems: "center" }}><input type="checkbox" style={{ width: "auto" }} checked={editDef.aktif} onChange={(e) => setEditDef({ ...editDef, aktif: e.target.checked })} /> Aktif</label>
              </div>
            </div>
            <div className="rowflex" style={{ marginTop: 10 }}>
              <button className="btn small" type="submit">Simpan Perubahan</button>
              <button className="btn small ghost" type="button" onClick={() => setEditDef(null)}>Batal</button>
            </div>
            <p style={{ fontSize: 12, marginBottom: 0 }}>Perubahan definisi berlaku untuk generate payroll berikutnya; slip yang sudah terbit tidak berubah (snapshot).</p>
          </form>
        )}
        <form onSubmit={async (ev) => {
          ev.preventDefault();
          const fd = new FormData(ev.currentTarget);
          try {
            await api.post("/komponen-gaji", {
              nama: String(fd.get("nama") || ""), jenis: String(fd.get("jenis") || "PENGHASILAN"), basis: String(fd.get("basis") || "NOMINAL"),
              nilai_persen: fd.get("nilai_persen") ? Number(fd.get("nilai_persen")) : undefined,
              nilai_nominal: fd.get("nilai_nominal") ? Number(fd.get("nilai_nominal")) : undefined,
              kena_pajak: fd.get("kena_pajak") === "on", masuk_dasar_bpjs: fd.get("masuk_dasar_bpjs") === "on", tetap: true,
            });
            setCatatan("Komponen gaji baru dibuat."); (ev.target as HTMLFormElement).reset(); load();
          } catch (e) { setErr(errMsg(e)); }
        }}>
          <div className="formgrid" style={{ marginTop: 12 }}>
            <div><label>Nama Komponen Baru</label><input name="nama" required /></div>
            <div><label>Jenis</label><select name="jenis"><option value="PENGHASILAN">Penghasilan</option><option value="POTONGAN">Potongan</option></select></div>
            <div><label>Basis</label><select name="basis"><option value="NOMINAL">Nominal</option><option value="PERSEN_POKOK">Persen Gaji Pokok</option><option value="PERSEN_BRUTO">Persen Bruto</option><option value="MANUAL">Manual</option></select></div>
            <div><label>Nilai Persen (%)</label><input name="nilai_persen" type="number" step="0.01" /></div>
            <div><label>Nilai Nominal (Rp)</label><input name="nilai_nominal" type="number" /></div>
            <div><label style={{ display: "flex", gap: 8, alignItems: "center" }}><input type="checkbox" name="kena_pajak" style={{ width: "auto" }} /> Kena Pajak</label><label style={{ display: "flex", gap: 8, alignItems: "center" }}><input type="checkbox" name="masuk_dasar_bpjs" style={{ width: "auto" }} /> Masuk Dasar BPJS</label></div>
          </div>
          <div className="rowflex" style={{ marginTop: 12 }}><button className="btn small mustard" type="submit">Buat Komponen</button></div>
        </form>
      </details>
    </div>
  );
}


function KarierSpPanel({ karyawanId, bisaKelola }: { karyawanId: number; bisaKelola: boolean }) {
  const [karier, setKarier] = useState<RiwayatKarier[]>([]);
  const [sp, setSp] = useState<SuratPeringatan[]>([]);
  const [err, setErr] = useState("");
  const [catatan, setCatatan] = useState("");
  const load = useCallback(async () => {
    try {
      setKarier(asList<RiwayatKarier>(await api.get(`/karyawan/${karyawanId}/karier`)));
      setSp(asList<SuratPeringatan>(await api.get(`/karyawan/${karyawanId}/sp`)));
    } catch (e) { setErr(errMsg(e)); }
  }, [karyawanId]);
  useEffect(() => { load(); }, [load]);
  async function tambahKarier(ev: React.FormEvent<HTMLFormElement>) {
    ev.preventDefault();
    const fd = new FormData(ev.currentTarget);
    try {
      await api.post(`/karyawan/${karyawanId}/karier`, {
        tanggal_efektif: String(fd.get("tanggal_efektif") || ""), jenis: String(fd.get("jenis") || "LAINNYA"),
        dari: String(fd.get("dari") || "") || undefined, ke: String(fd.get("ke") || "") || undefined,
        keterangan: String(fd.get("keterangan") || "") || undefined,
      });
      setCatatan("Riwayat karier dicatat."); (ev.target as HTMLFormElement).reset(); load();
    } catch (e) { setErr(errMsg(e)); }
  }
  async function tambahSp(ev: React.FormEvent<HTMLFormElement>) {
    ev.preventDefault();
    const fd = new FormData(ev.currentTarget);
    try {
      await api.post(`/karyawan/${karyawanId}/sp`, {
        tingkat: String(fd.get("tingkat") || "SP1"), tanggal: String(fd.get("tanggal") || ""),
        alasan: String(fd.get("alasan") || ""), berlaku_sampai: String(fd.get("berlaku_sampai") || ""),
      });
      setCatatan("Surat peringatan diterbitkan."); (ev.target as HTMLFormElement).reset(); load();
    } catch (e) { setErr(errMsg(e)); }
  }
  async function ubahStatusSp(s: SuratPeringatan, status: string) {
    try { await api.put(`/karyawan/${karyawanId}/sp/${s.id}/status`, { status }); setCatatan(`SP ${s.tingkat} -> ${status}.`); load(); }
    catch (e) { setErr(errMsg(e)); }
  }
  // Form UBAH riwayat karier & SP (PUT tersedia di backend; dulu
  // hanya bisa dibuat dari UI, tidak bisa dikoreksi).
  const [editKarier, setEditKarier] = useState<RiwayatKarier | null>(null);
  const [editSp, setEditSp] = useState<SuratPeringatan | null>(null);
  async function simpanEditKarier(ev: React.FormEvent<HTMLFormElement>) {
    ev.preventDefault();
    if (!editKarier) return;
    const fd = new FormData(ev.currentTarget);
    try {
      await api.put(`/karyawan/${karyawanId}/karier/${editKarier.id}`, {
        tanggal_efektif: String(fd.get("tanggal_efektif") || ""), jenis: String(fd.get("jenis") || "LAINNYA"),
        dari: String(fd.get("dari") || "") || undefined, ke: String(fd.get("ke") || "") || undefined,
        keterangan: String(fd.get("keterangan") || "") || undefined,
      });
      setCatatan("Riwayat karier diperbarui."); setEditKarier(null); load();
    } catch (e) { setErr(errMsg(e)); }
  }
  async function simpanEditSp(ev: React.FormEvent<HTMLFormElement>) {
    ev.preventDefault();
    if (!editSp) return;
    const fd = new FormData(ev.currentTarget);
    try {
      await api.put(`/karyawan/${karyawanId}/sp/${editSp.id}`, {
        tingkat: String(fd.get("tingkat") || "SP1"), tanggal: String(fd.get("tanggal") || ""),
        alasan: String(fd.get("alasan") || ""), berlaku_sampai: String(fd.get("berlaku_sampai") || ""),
      });
      setCatatan("Surat peringatan diperbarui."); setEditSp(null); load();
    } catch (e) { setErr(errMsg(e)); }
  }
  return (
    <div style={{ marginTop: 22, borderTop: "3px solid #3B2314", paddingTop: 16 }}>
      <h3 style={{ marginTop: 0 }}>Riwayat Karier & Surat Peringatan</h3>
      {err && <div className="banner">⚠️ {err}</div>}
      {catatan && <div className="notice">✅ {catatan}</div>}
      {karier.length === 0 ? <div className="empty">Belum ada riwayat karier.</div> : (
        <div style={{ overflowX: "auto" }}><table>
          <thead><tr><th>Tgl Efektif</th><th>Jenis</th><th>Dari</th><th>Ke</th><th>Keterangan</th>{bisaKelola && <th>Aksi</th>}</tr></thead>
          <tbody>{karier.map((k) => <tr key={k.id}><td>{k.tanggal_efektif}</td><td><b>{k.jenis}</b></td><td>{k.dari || "—"}</td><td>{k.ke || "—"}</td><td>{k.keterangan || "—"}</td>{bisaKelola && <td><button className="btn small ghost" type="button" onClick={() => setEditKarier(k)}>Ubah</button></td>}</tr>)}</tbody>
        </table></div>
      )}
      {bisaKelola && editKarier && (
        <form onSubmit={simpanEditKarier} key={`karier-${editKarier.id}`}>
          <div className="formgrid" style={{ marginTop: 10 }}>
            <div><label>Tanggal Efektif</label><input type="date" name="tanggal_efektif" required defaultValue={editKarier.tanggal_efektif} /></div>
            <div><label>Jenis</label><select name="jenis" defaultValue={editKarier.jenis}>{JENIS_KARIER.map((j) => <option key={j}>{j}</option>)}</select></div>
            <div><label>Dari (snapshot teks)</label><input name="dari" defaultValue={editKarier.dari || ""} /></div>
            <div><label>Ke (snapshot teks)</label><input name="ke" defaultValue={editKarier.ke || ""} /></div>
            <div><label>Keterangan</label><input name="keterangan" defaultValue={editKarier.keterangan || ""} /></div>
          </div>
          <div className="rowflex" style={{ marginTop: 10 }}><button className="btn small" type="submit">Simpan Perubahan Karier</button><button className="btn small ghost" type="button" onClick={() => setEditKarier(null)}>Batal</button></div>
        </form>
      )}
      {bisaKelola && (
        <form onSubmit={tambahKarier}>
          <div className="formgrid" style={{ marginTop: 10 }}>
            <div><label>Tanggal Efektif</label><input type="date" name="tanggal_efektif" required /></div>
            <div><label>Jenis</label><select name="jenis">{JENIS_KARIER.map((j) => <option key={j}>{j}</option>)}</select></div>
            <div><label>Dari (snapshot teks)</label><input name="dari" placeholder="cth. Staf" /></div>
            <div><label>Ke (snapshot teks)</label><input name="ke" placeholder="cth. Supervisor" /></div>
            <div><label>Keterangan</label><input name="keterangan" /></div>
          </div>
          <div className="rowflex" style={{ marginTop: 10 }}><button className="btn small" type="submit">Catat Riwayat</button></div>
        </form>
      )}
      <h4 style={{ marginBottom: 6 }}>Surat Peringatan</h4>
      {sp.length === 0 ? <div className="empty">Tidak ada surat peringatan.</div> : (
        <div style={{ overflowX: "auto" }}><table>
          <thead><tr><th>Tingkat</th><th>Tanggal</th><th>Alasan</th><th>Berlaku Sampai</th><th>Status</th><th>Aksi</th></tr></thead>
          <tbody>{sp.map((s) => <tr key={s.id}><td><b>{s.tingkat}</b></td><td>{s.tanggal}</td><td>{s.alasan}</td><td>{s.berlaku_sampai}</td><td><span className={`chip ${s.status_tampil === "BERLAKU" ? "menunggu" : "nonaktif"}`}>{s.status_tampil}</span></td><td>{bisaKelola && <div className="rowflex"><button className="btn small ghost" type="button" onClick={() => setEditSp(s)}>Ubah</button>{s.status === "AKTIF" && <><button className="btn small brick" type="button" onClick={() => ubahStatusSp(s, "DICABUT")}>Cabut</button><button className="btn small ghost" type="button" onClick={() => ubahStatusSp(s, "DIARSIPKAN")}>Arsipkan</button></>}</div>}</td></tr>)}</tbody>
        </table></div>
      )}
      {bisaKelola && editSp && (
        <form onSubmit={simpanEditSp} key={`sp-${editSp.id}`}>
          <div className="formgrid" style={{ marginTop: 10 }}>
            <div><label>Tingkat</label><select name="tingkat" defaultValue={editSp.tingkat}><option>SP1</option><option>SP2</option><option>SP3</option></select></div>
            <div><label>Tanggal</label><input type="date" name="tanggal" required defaultValue={editSp.tanggal} /></div>
            <div><label>Berlaku Sampai</label><input type="date" name="berlaku_sampai" required defaultValue={editSp.berlaku_sampai} /></div>
            <div><label>Alasan</label><input name="alasan" required defaultValue={editSp.alasan} /></div>
          </div>
          <div className="rowflex" style={{ marginTop: 10 }}><button className="btn small mustard" type="submit">Simpan Perubahan SP</button><button className="btn small ghost" type="button" onClick={() => setEditSp(null)}>Batal</button></div>
        </form>
      )}
      {bisaKelola && (
        <form onSubmit={tambahSp}>
          <div className="formgrid" style={{ marginTop: 10 }}>
            <div><label>Tingkat</label><select name="tingkat"><option>SP1</option><option>SP2</option><option>SP3</option></select></div>
            <div><label>Tanggal</label><input type="date" name="tanggal" required /></div>
            <div><label>Berlaku Sampai</label><input type="date" name="berlaku_sampai" required /></div>
            <div><label>Alasan</label><input name="alasan" required /></div>
          </div>
          <div className="rowflex" style={{ marginTop: 10 }}><button className="btn small mustard" type="submit">Terbitkan SP</button></div>
        </form>
      )}
    </div>
  );
}


/** Panel ringkas pelatihan & sertifikasi karyawan (migrasi 021):
 *  daftar + tambah cepat; pengelolaan penuh di halaman Pelatihan. */
function PelatihanPanel({ karyawanId, bisaKelola }: { karyawanId: number; bisaKelola: boolean }) {
  const [rows, setRows] = useState<Pelatihan[]>([]);
  const [err, setErr] = useState("");
  const load = useCallback(async () => {
    try { setRows(asList<Pelatihan>(await api.get(`/pelatihan?karyawan_id=${karyawanId}`))); }
    catch (e) { setErr(errMsg(e)); }
  }, [karyawanId]);
  useEffect(() => { load(); }, [load]);
  async function tambah(ev: React.FormEvent<HTMLFormElement>) {
    ev.preventDefault();
    const fd = new FormData(ev.currentTarget);
    try {
      await api.post("/pelatihan", {
        karyawan_id: karyawanId,
        nama_pelatihan: String(fd.get("nama_pelatihan") || ""), penyelenggara: String(fd.get("penyelenggara") || ""),
        tanggal_mulai: String(fd.get("tanggal_mulai") || ""), tanggal_selesai: String(fd.get("tanggal_selesai") || ""),
        nomor_sertifikat: String(fd.get("nomor_sertifikat") || "") || null,
        berlaku_sampai: String(fd.get("berlaku_sampai") || "") || null,
        keterangan: String(fd.get("keterangan") || "") || null,
      });
      ev.currentTarget.reset();
      load();
    } catch (e) { setErr(errMsg(e)); }
  }
  const label = (s: string) => s === "MENDEKATI_KEDALUWARSA" ? "Mendekati Kedaluwarsa" : s === "KEDALUWARSA" ? "Kedaluwarsa" : "Aktif";
  return (
    <div style={{ marginTop: 22 }}>
      <h3 style={{ marginBottom: 6 }}>Pelatihan & Sertifikasi</h3>
      {err && <div className="errorbox" style={{ marginBottom: 8 }}>{err}</div>}
      {rows.length === 0 ? <div className="empty">Belum ada pelatihan tercatat.</div> : (
        <div style={{ overflowX: "auto" }}>
          <table>
            <thead><tr><th>Pelatihan</th><th>Penyelenggara</th><th>Berlaku Sampai</th><th>Status</th></tr></thead>
            <tbody>
              {rows.map((p) => (
                <tr key={p.id}>
                  <td><b>{p.nama_pelatihan}</b></td><td>{p.penyelenggara}</td>
                  <td>{p.berlaku_sampai || "—"}</td>
                  <td><span className={`chip ${p.status_sertifikat === "KEDALUWARSA" ? "ditolak" : p.status_sertifikat === "MENDEKATI_KEDALUWARSA" ? "menunggu" : "disetujui"}`}>{label(p.status_sertifikat)}</span></td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}
      {bisaKelola && (
        <form onSubmit={tambah} style={{ marginTop: 10 }}>
          <div className="formgrid">
            <div><label>Nama Pelatihan</label><input name="nama_pelatihan" required /></div>
            <div><label>Penyelenggara</label><input name="penyelenggara" required /></div>
            <div><label>Tanggal Mulai</label><input name="tanggal_mulai" type="date" required /></div>
            <div><label>Tanggal Selesai</label><input name="tanggal_selesai" type="date" required /></div>
            <div><label>Nomor Sertifikat</label><input name="nomor_sertifikat" /></div>
            <div><label>Berlaku Sampai</label><input name="berlaku_sampai" type="date" /></div>
            <div><label>Keterangan</label><input name="keterangan" /></div>
          </div>
          <div style={{ marginTop: 10 }}><button className="btn small" type="submit">+ Tambah Pelatihan</button></div>
        </form>
      )}
    </div>
  );
}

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
  const [provinsiList, setProvinsiList] = useState<string[]>([]);
  const [cabangList, setCabangList] = useState<Cabang[]>([]);
  const [cabangFilter, setCabangFilter] = useState("");
  const [peringatanUmk, setPeringatanUmk] = useState<Map<number, PeringatanUmk>>(new Map());
  const [imporHasil, setImporHasil] = useState<ImporHasil | null>(null);
  const imporRef = useRef<HTMLInputElement | null>(null);
  const timer = useRef<ReturnType<typeof setTimeout> | null>(null);

  const loadDivisi = useCallback(async () => {
    try { setDivisiList(asList<string>(await api.get("/karyawan/divisi"))); }
    catch { /* daftar divisi gagal dimuat: filter tetap bisa dipakai apa adanya */ }
  }, []);

  const load = useCallback(async (q = search, d = divisi, s = status, c = cabangFilter) => {
    const params = new URLSearchParams();
    if (q) params.set("search", q);
    if (d) params.set("divisi", d);
    if (s) params.set("status", s);
    if (c) params.set("cabang_id", c);
    try { setList(asList<Karyawan>(await api.get(`/karyawan?${params.toString()}`))); setError(""); }
    catch (e) { setError(errMsg(e)); }
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [divisi, status]);

  useEffect(() => { load("", "", ""); loadDivisi(); }, []); // muat awal
  useEffect(() => {
    (async () => {
      try { setProvinsiList(asList<string>(await api.get("/upah-minimum/provinsi"))); } catch { /* pemilih provinsi kosong tidak fatal */ }
      try { setCabangList(asList<Cabang>(await api.get("/cabang"))); } catch { /* pemilih cabang kosong tidak fatal */ }
      try {
        const p = asList<PeringatanUmk>(await api.get("/upah-minimum/peringatan"));
        setPeringatanUmk(new Map(p.map((x) => [x.karyawan_id, x])));
      } catch { /* lencana UMK gagal dimuat tidak menghalangi halaman */ }
    })();
  }, []);
  useEffect(() => {
    if (timer.current) clearTimeout(timer.current);
    timer.current = setTimeout(() => load(search, divisi, status, cabangFilter), 350); // debounce pencarian — nilai filter diteruskan eksplisit agar tidak stale
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [search, divisi, status, cabangFilter]);

  async function simpan(e: React.FormEvent) {
    e.preventDefault();
    if (!form) return;
    // Validasi dasar di klien sebelum kirim (API tetap validator utama).
    if (!(form.nama || "").trim()) { setError("Nama wajib diisi."); return; }
    if (!/^[^\s@]+@[^\s@]+\.[^\s@]+$/.test(form.email || "")) { setError("Format email tidak valid (contoh: nama@perusahaan.id)."); return; }
    if (!(form.divisi || "").trim()) { setError("Divisi wajib diisi — pilih dari daftar atau ketik divisi baru."); return; }
    if (Number(form.gaji_pokok || 0) <= 0) { setError("Gaji pokok harus lebih besar dari 0."); return; }
    const payload = { ...form, gaji_pokok: Number(form.gaji_pokok || 0), cabang_id: form.cabang_id ? Number(form.cabang_id) : null, atasan_id: form.atasan_id ? Number(form.atasan_id) : null, kelas_risiko_jkk: form.kelas_risiko_jkk ? Number(form.kelas_risiko_jkk) : undefined, ikut_bpjs_kes: !!form.ikut_bpjs_kes, ikut_bpjs_tk: !!form.ikut_bpjs_tk };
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
        {isAdminHR && <>
          <input ref={imporRef} type="file" accept=".csv,text/csv" style={{ display: "none" }} onChange={async (e) => {
            const f = e.target.files?.[0];
            e.target.value = "";
            if (!f) return;
            try {
              const fd = new FormData();
              fd.append("file", f);
              const hasil = await api.upload<ImporHasil>("/karyawan/impor", fd);
              setImporHasil(hasil);
              setNotice(`Impor selesai: ${hasil.berhasil} berhasil, ${hasil.gagal} gagal dari ${hasil.total} baris.`);
              load(search, divisi, status); loadDivisi();
            } catch (err) { setError(errMsg(err)); }
          }} />
          <button className="btn ghost" onClick={() => downloadWithAuth("/karyawan/impor/template", "template-impor-karyawan.csv").catch((err) => setError(errMsg(err)))}>Unduh Template CSV</button>
          <button className="btn mustard" onClick={() => imporRef.current?.click()}>Impor CSV</button>
        </>}
        <button className="btn" onClick={() => setForm({ ...EMPTY })}>+ Tambah Karyawan</button>
      </PageHead>
      {imporHasil && (
        <div className="card" style={{ marginBottom: 14 }}>
          <b>Hasil Impor:</b> {imporHasil.berhasil} berhasil, {imporHasil.gagal} gagal dari {imporHasil.total} baris data.
          <div style={{ overflowX: "auto", marginTop: 8 }}><table>
            <thead><tr><th>Baris</th><th>Status</th><th>Pesan</th></tr></thead>
            <tbody>{imporHasil.rincian.map((r) => <tr key={r.baris}><td>{r.baris}</td><td><span className={`chip ${r.berhasil ? "aktif" : "nonaktif"}`}>{r.berhasil ? "Berhasil" : "Gagal"}</span></td><td>{r.pesan}</td></tr>)}</tbody>
          </table></div>
          <button className="btn small ghost" style={{ marginTop: 8 }} onClick={() => setImporHasil(null)}>Tutup Laporan</button>
        </div>
      )}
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
          <div>
            <label>Cabang</label>
            <select value={cabangFilter} onChange={(e) => setCabangFilter(e.target.value)}>
              <option value="">Semua Cabang</option>
              {cabangList.map((c) => <option key={c.id} value={c.id}>{c.nama}</option>)}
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
                    <td>{k.tanggal_masuk}</td><td>{rupiah(k.gaji_pokok)}{peringatanUmk.has(k.id) && <div><span className="chip nonaktif" title={`Di bawah upah minimum ${peringatanUmk.get(k.id)?.wilayah_label} (${peringatanUmk.get(k.id)?.tahun}): ${rupiah(peringatanUmk.get(k.id)?.upah_minimum)}`}>⚠ Di bawah UMK {rupiah(peringatanUmk.get(k.id)?.upah_minimum)}</span></div>}</td>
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
                <div><label>Status PTKP</label>
                  <select value={form.status_ptkp || "TK/0"} onChange={(e) => setForm({ ...form, status_ptkp: e.target.value })}>
                    {STATUS_PTKP.map((s) => <option key={s}>{s}</option>)}
                  </select>
                </div>
                <div><label>NPWP</label><input value={form.npwp || ""} onChange={(e) => setForm({ ...form, npwp: e.target.value })} placeholder="Opsional" /></div>
                <div><label>Kelas Risiko JKK</label>
                  <select value={form.kelas_risiko_jkk ?? 1} onChange={(e) => setForm({ ...form, kelas_risiko_jkk: Number(e.target.value) })}>
                    {[1,2,3,4,5].map((n) => <option key={n} value={n}>Kelas {n}</option>)}
                  </select>
                </div>
                <div><label>Atasan Langsung</label>
                  <select value={form.atasan_id ?? ""} onChange={(e) => setForm({ ...form, atasan_id: e.target.value ? Number(e.target.value) : null })}>
                    <option value="">— Tanpa atasan (langsung ke HR) —</option>
                    {list.filter((k) => k.status === "Aktif" && k.id !== form.id).map((k) => <option key={k.id} value={k.id}>{k.nama} ({k.divisi})</option>)}
                  </select>
                </div>
                <div><label>Jenis Kelamin</label>
                  <select value={form.jenis_kelamin || ""} onChange={(e) => setForm({ ...form, jenis_kelamin: e.target.value || null })}>
                    <option value="">— Belum diisi —</option>
                    <option value="L">L — Laki-laki</option>
                    <option value="P">P — Perempuan</option>
                  </select>
                </div>
                <div><label>Provinsi (wilayah upah minimum)</label>
                  <input list="daftar-provinsi" value={form.provinsi || ""} onChange={(e) => setForm({ ...form, provinsi: e.target.value })} placeholder="Pilih / ketik provinsi…" />
                  <datalist id="daftar-provinsi">
                    {provinsiList.map((p) => <option key={p} value={p} />)}
                  </datalist>
                </div>
                <div><label>Kabupaten/Kota (untuk UMK)</label><input value={form.kabupaten_kota || ""} onChange={(e) => setForm({ ...form, kabupaten_kota: e.target.value })} placeholder="Opsional, cth. Kota Jambi" /></div>
                <div><label>Cabang</label>
                  <select value={form.cabang_id || ""} onChange={(e) => setForm({ ...form, cabang_id: e.target.value ? Number(e.target.value) : null })}>
                    <option value="">— Belum ditentukan —</option>
                    {cabangList.filter((c) => c.aktif || c.id === form.cabang_id).map((c) => <option key={c.id} value={c.id}>{c.nama} ({c.kota})</option>)}
                  </select>
                </div>
                <div><label>Nama Bank</label><input value={form.nama_bank || ""} onChange={(e) => setForm({ ...form, nama_bank: e.target.value })} placeholder="cth. BCA" /></div>
                <div><label>Rekening Bank</label><input value={form.rekening_bank || ""} onChange={(e) => setForm({ ...form, rekening_bank: e.target.value })} /></div>
                <div><label style={{ display: "flex", gap: 8, alignItems: "center", textTransform: "none", letterSpacing: 0, fontSize: 14 }}><input type="checkbox" style={{ width: "auto" }} checked={form.ikut_bpjs_kes ?? true} onChange={(e) => setForm({ ...form, ikut_bpjs_kes: e.target.checked })} /> Ikut BPJS Kesehatan</label></div>
                <div><label style={{ display: "flex", gap: 8, alignItems: "center", textTransform: "none", letterSpacing: 0, fontSize: 14 }}><input type="checkbox" style={{ width: "auto" }} checked={form.ikut_bpjs_tk ?? true} onChange={(e) => setForm({ ...form, ikut_bpjs_tk: e.target.checked })} /> Ikut BPJS Ketenagakerjaan</label></div>
              </div>
              <div className="rowflex" style={{ marginTop: 16 }}>
                <button className="btn" type="submit">Simpan</button>
                <button className="btn ghost" type="button" onClick={() => setForm(null)}>Batal</button>
              </div>
            </form>
            {/* Dokumen hanya untuk karyawan yang sudah tersimpan (mode edit);
                panel ditaruh di luar <form> karyawan agar form unggahnya tidak bersarang. */}
            {form.id ? <KomponenKaryawanPanel karyawanId={form.id} /> : null}
            {form.id ? <KarierSpPanel karyawanId={form.id} bisaKelola={bisaUnggahDokumen} /> : null}
            {form.id ? <PelatihanPanel karyawanId={form.id} bisaKelola={bisaUnggahDokumen} /> : null}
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
