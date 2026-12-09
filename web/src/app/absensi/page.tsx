"use client";
import { useCallback, useEffect, useRef, useState } from "react";
import AppShell, { PageHead, ErrorBox } from "@/components/AppShell";
import { api, asList, errMsg, type Absensi, type JamKerja, type Karyawan, type ParameterItem, type Roster } from "@/lib/api";
import { useAuth } from "@/store/auth";

function labelPenanda(p: string): string {
  if (p === "DALAM_RADIUS") return "Dalam Radius";
  if (p === "LUAR_RADIUS") return "Luar Radius";
  return "Tanpa Lokasi";
}

/** Thumbnail foto absensi: berkas diambil lewat API ber-token lalu
 * ditampilkan sebagai object URL (tidak bisa <img src> langsung). */
function FotoKecil({ path, label, onBuka }: { path: string; label: string; onBuka: (path: string, label: string) => void }) {
  const [src, setSrc] = useState("");
  useEffect(() => {
    let url = "";
    let batal = false;
    api.blobUrl(path).then((u) => { if (!batal) { url = u; setSrc(u); } }).catch(() => { /* foto gagal dimuat: biarkan kosong */ });
    return () => { batal = true; if (url) URL.revokeObjectURL(url); };
  }, [path]);
  if (!src) return <span style={{ fontSize: 12 }}>…</span>;
  return (
    // eslint-disable-next-line @next/next/no-img-element
    <img src={src} alt={label} title={label} onClick={() => onBuka(path, label)}
      style={{ width: 42, height: 42, objectFit: "cover", borderRadius: 6, cursor: "pointer", border: "2px solid #3B2314" }} />
  );
}

/** Penampil foto ukuran penuh (lightbox) untuk thumbnail rekap. */
function FotoBesar({ path, label, onTutup }: { path: string; label: string; onTutup: () => void }) {
  const [src, setSrc] = useState("");
  useEffect(() => {
    let url = "";
    let batal = false;
    api.blobUrl(path).then((u) => { if (!batal) { url = u; setSrc(u); } }).catch(() => { /* abaikan */ });
    return () => { batal = true; if (url) URL.revokeObjectURL(url); };
  }, [path]);
  return (
    <div className="modal-bg" role="dialog" aria-modal="true" onClick={onTutup}>
      <div className="modal" onClick={(e) => e.stopPropagation()}>
        <h3 style={{ marginTop: 0 }}>{label}</h3>
        {src
          // eslint-disable-next-line @next/next/no-img-element
          ? <img src={src} alt={label} style={{ width: "100%", borderRadius: 8 }} />
          : <div className="empty">Memuat foto…</div>}
        <div className="rowflex" style={{ marginTop: 12 }}>
          <button className="btn ghost" onClick={onTutup}>Tutup</button>
        </div>
      </div>
    </div>
  );
}

/**
 * Panel ABSENSI ONLINE khusus peran Karyawan: absen masuk/keluar
 * untuk diri sendiri dengan foto kamera (getUserMedia) + GPS
 * (navigator.geolocation). Foto WAJIB kecuali Admin HR mematikan
 * parameter absensi.foto_wajib; GPS opsional — gagal/ditolak tidak
 * menghalangi absensi (server menandainya TANPA_LOKASI).
 */
function PanelAbsensiOnline({ barisHariIni, onBerhasil, onError }: {
  barisHariIni?: Absensi;
  onBerhasil: (a: Absensi, mode: "masuk" | "keluar") => void;
  onError: (msg: string) => void;
}) {
  const [mode, setMode] = useState<"masuk" | "keluar" | null>(null);
  const [fotoBlob, setFotoBlob] = useState<Blob | null>(null);
  const [fotoPreview, setFotoPreview] = useState("");
  const [kameraError, setKameraError] = useState("");
  const [gpsTeks, setGpsTeks] = useState("");
  const [coords, setCoords] = useState<{ lat: number; long: number } | null>(null);
  const [mengirim, setMengirim] = useState(false);
  const [fotoWajib, setFotoWajib] = useState(true);
  const videoRef = useRef<HTMLVideoElement | null>(null);
  const streamRef = useRef<MediaStream | null>(null);

  const statusHari = !barisHariIni?.jam_masuk ? "belum" : !barisHariIni?.jam_keluar ? "masuk" : "keluar";

  useEffect(() => {
    api.get("/parameter").then((rows) => {
      const p = asList<ParameterItem>(rows).find((x) => x.kunci === "absensi.foto_wajib");
      if (p) setFotoWajib(p.nilai !== "0");
    }).catch(() => { /* gagal baca parameter: anggap wajib */ });
  }, []);

  const hentikanKamera = useCallback(() => {
    streamRef.current?.getTracks().forEach((t) => t.stop());
    streamRef.current = null;
  }, []);
  useEffect(() => () => { streamRef.current?.getTracks().forEach((t) => t.stop()); }, []);
  // Pasang stream ke elemen <video> setiap kamera dibuka ulang.
  useEffect(() => {
    if (mode && !fotoPreview && videoRef.current && streamRef.current) {
      videoRef.current.srcObject = streamRef.current;
    }
  }, [mode, fotoPreview]);

  async function mulai(m: "masuk" | "keluar") {
    setMode(m);
    setFotoBlob(null);
    if (fotoPreview) URL.revokeObjectURL(fotoPreview);
    setFotoPreview("");
    setKameraError("");
    setCoords(null);
    setGpsTeks("Mengambil lokasi…");
    if (typeof navigator !== "undefined" && navigator.geolocation) {
      navigator.geolocation.getCurrentPosition(
        (pos) => { setCoords({ lat: pos.coords.latitude, long: pos.coords.longitude }); setGpsTeks(`📍 Lokasi didapat (±${Math.round(pos.coords.accuracy)} m)`); },
        () => setGpsTeks("📍 Lokasi gagal/ditolak — absensi tetap dicatat tanpa lokasi"),
        { timeout: 8000, maximumAge: 30000 },
      );
    } else {
      setGpsTeks("📍 Perangkat tidak mendukung GPS — absensi tetap dicatat tanpa lokasi");
    }
    try {
      if (!navigator.mediaDevices?.getUserMedia) throw new Error("getUserMedia tidak tersedia");
      const stream = await navigator.mediaDevices.getUserMedia({ video: { facingMode: "user" }, audio: false });
      streamRef.current = stream;
      if (videoRef.current) videoRef.current.srcObject = stream;
    } catch {
      setKameraError(
        "Kamera tidak dapat diakses. Foto WAJIB untuk absensi online — pastikan izin kamera diberikan " +
        "dan halaman dibuka lewat HTTPS atau localhost (browser memblokir kamera di alamat non-aman). " +
        "Bila perangkat tidak memiliki kamera, hubungi Admin HR/Manajer untuk pencatatan manual, " +
        "atau minta Admin HR mematikan parameter “Absensi online — foto wajib”.");
    }
  }

  function ambilFoto() {
    const v = videoRef.current;
    if (!v) return;
    const canvas = document.createElement("canvas");
    canvas.width = v.videoWidth || 640;
    canvas.height = v.videoHeight || 480;
    const ctx = canvas.getContext("2d");
    if (!ctx) return;
    ctx.drawImage(v, 0, 0, canvas.width, canvas.height);
    canvas.toBlob((b) => {
      if (!b) return;
      setFotoBlob(b);
      setFotoPreview(URL.createObjectURL(b));
      hentikanKamera();
    }, "image/jpeg", 0.85);
  }

  function batal() {
    hentikanKamera();
    setMode(null);
    setFotoBlob(null);
    if (fotoPreview) URL.revokeObjectURL(fotoPreview);
    setFotoPreview("");
    setKameraError("");
  }

  async function kirim() {
    if (!mode) return;
    if (fotoWajib && !fotoBlob) { onError("Ambil foto terlebih dahulu — foto wajib untuk absensi online."); return; }
    setMengirim(true);
    try {
      const fd = new FormData();
      if (fotoBlob) fd.append("foto", fotoBlob, mode === "masuk" ? "absen-masuk.jpg" : "absen-keluar.jpg");
      if (coords) { fd.append("lat", String(coords.lat)); fd.append("long", String(coords.long)); }
      const hasil = await api.upload<Absensi>(`/absensi/${mode}-online`, fd);
      const m = mode;
      batal();
      onBerhasil(hasil, m);
    } catch (e) { onError(errMsg(e)); }
    finally { setMengirim(false); }
  }

  return (
    <div className="card" style={{ marginBottom: 18 }}>
      <h2 style={{ marginTop: 0 }}>📸 Absensi Online — Foto &amp; GPS</h2>
      <p style={{ margin: "4px 0 12px", fontSize: 14 }}>
        {statusHari === "belum" && "Status hari ini: Anda belum absen masuk."}
        {statusHari === "masuk" && <>Status hari ini: sudah absen masuk pukul <b>{barisHariIni?.jam_masuk}</b> ({barisHariIni?.status}){barisHariIni?.penanda_lokasi ? <> — 📍 {labelPenanda(barisHariIni.penanda_lokasi)}</> : ""}.</>}
        {statusHari === "keluar" && <>Status hari ini: absen masuk <b>{barisHariIni?.jam_masuk}</b> dan absen keluar <b>{barisHariIni?.jam_keluar}</b>. Terima kasih!</>}
      </p>
      {!mode && (
        <div className="rowflex">
          <button className="btn olive" disabled={statusHari !== "belum"} onClick={() => mulai("masuk")}>📸 ABSEN MASUK</button>
          <button className="btn mustard" disabled={statusHari !== "masuk"} onClick={() => mulai("keluar")}>📸 ABSEN KELUAR</button>
        </div>
      )}
      {mode && (
        <div style={{ marginTop: 6 }}>
          <b>{mode === "masuk" ? "Absen Masuk" : "Absen Keluar"}</b>
          <div style={{ fontSize: 13, margin: "4px 0 10px" }}>{gpsTeks || "📍 Menyiapkan lokasi…"}</div>
          {kameraError && <div className="notice" style={{ background: "#fde8e0", marginBottom: 10 }}>⚠️ {kameraError}</div>}
          {!fotoPreview && !kameraError && (
            <>
              <video ref={videoRef} autoPlay playsInline muted
                style={{ width: "100%", maxWidth: 420, borderRadius: 10, border: "3px solid #3B2314", background: "#000", display: "block" }} />
              <div className="rowflex" style={{ marginTop: 10 }}>
                <button className="btn" onClick={ambilFoto}>📷 Ambil Foto</button>
                <button className="btn ghost" onClick={batal}>Batal</button>
              </div>
            </>
          )}
          {fotoPreview && (
            <>
              {/* eslint-disable-next-line @next/next/no-img-element */}
              <img src={fotoPreview} alt="Foto absensi" style={{ width: "100%", maxWidth: 420, borderRadius: 10, border: "3px solid #3B2314", display: "block" }} />
              <div className="rowflex" style={{ marginTop: 10 }}>
                <button className="btn olive" disabled={mengirim} onClick={kirim}>{mengirim ? "Mengirim…" : mode === "masuk" ? "✅ Kirim Absen Masuk" : "✅ Kirim Absen Keluar"}</button>
                <button className="btn mustard" disabled={mengirim} onClick={() => mulai(mode)}>🔁 Ambil Ulang</button>
                <button className="btn ghost" disabled={mengirim} onClick={batal}>Batal</button>
              </div>
            </>
          )}
          {kameraError && !fotoWajib && (
            <div className="rowflex" style={{ marginTop: 10 }}>
              <button className="btn olive" disabled={mengirim} onClick={kirim}>{mengirim ? "Mengirim…" : "Kirim tanpa foto (diizinkan Admin HR)"}</button>
              <button className="btn ghost" disabled={mengirim} onClick={batal}>Batal</button>
            </div>
          )}
          {kameraError && fotoWajib && (
            <div className="rowflex" style={{ marginTop: 10 }}>
              <button className="btn ghost" onClick={batal}>Tutup</button>
            </div>
          )}
        </div>
      )}
    </div>
  );
}

function chipClass(status: string) {
  const s = (status || "").toLowerCase();
  if (s.includes("hadir")) return "hadir";
  if (s.includes("terlambat")) return "terlambat";
  if (s.includes("dinas")) return "dinas";
  if (s.includes("izin") || s.includes("cuti") || s.includes("sakit")) return "izin";
  if (s.includes("alpa")) return "alpa";
  return "default";
}

const HARI = ["", "Sen", "Sel", "Rab", "Kam", "Jum", "Sab", "Min"];
function labelHari(hk: string | null): string {
  if (!hk) return "—";
  return hk.split(",").map((d) => HARI[Number(d)] || d).join(", ");
}
const POLA_KOSONG: Partial<JamKerja> = {
  nama: "", tipe: "SHIFT", jam_masuk: "09:00", jam_keluar: "17:00",
  lintas_hari: false, toleransi_menit: 0, hari_kerja: "1,2,3,4,5", aktif: true,
};

export default function AbsensiPage() {
  const user = useAuth((s) => s.user);
  const canManage = user?.peran === "Admin HR" || user?.peran === "Manajer";
  const isKaryawan = user?.peran === "Karyawan";
  const [fotoBesar, setFotoBesar] = useState<{ path: string; label: string } | null>(null);
  const [list, setList] = useState<Absensi[]>([]);
  const [karyawan, setKaryawan] = useState<Karyawan[]>([]);
  const [selected, setSelected] = useState<number>(0);
  const [error, setError] = useState("");
  const [notice, setNotice] = useState("");
  // Jam kerja & roster (fixed + shift)
  const [pola, setPola] = useState<JamKerja[]>([]);
  const [roster, setRoster] = useState<Roster[]>([]);
  const [polaForm, setPolaForm] = useState<Partial<JamKerja> | null>(null);
  const [rosterForm, setRosterForm] = useState<{ karyawan_id: number; tanggal: string; jam_kerja_id: number }>({ karyawan_id: 0, tanggal: "", jam_kerja_id: 0 });

  const load = useCallback(async () => {
    try {
      setList(asList<Absensi>(await api.get("/absensi")));
      const ks = asList<Karyawan>(await api.get("/karyawan"));
      setKaryawan(ks);
      if (ks.length && !selected) setSelected(ks[0].id);
      setPola(asList<JamKerja>(await api.get("/jam-kerja")));
      setRoster(asList<Roster>(await api.get("/roster")));
      setError("");
    } catch (e) { setError(errMsg(e)); }
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);
  useEffect(() => { load(); }, [load]);

  async function simpanPola(e: React.FormEvent) {
    e.preventDefault();
    if (!polaForm) return;
    if (!(polaForm.nama || "").trim()) { setError("Nama pola wajib diisi."); return; }
    if (polaForm.jam_masuk === polaForm.jam_keluar) { setError("Jam masuk dan jam keluar tidak boleh sama."); return; }
    const payload = {
      nama: polaForm.nama, tipe: polaForm.tipe,
      jam_masuk: polaForm.jam_masuk, jam_keluar: polaForm.jam_keluar,
      lintas_hari: polaForm.tipe === "SHIFT" ? !!polaForm.lintas_hari : false,
      toleransi_menit: Number(polaForm.toleransi_menit || 0),
      hari_kerja: polaForm.tipe === "TETAP" ? (polaForm.hari_kerja || "1,2,3,4,5") : null,
    };
    try {
      if (polaForm.id) { await api.put(`/jam-kerja/${polaForm.id}`, payload); setNotice(`Pola "${polaForm.nama}" diperbarui. Riwayat absensi lama tidak berubah (memakai snapshot).`); }
      else { await api.post("/jam-kerja", payload); setNotice(`Pola "${polaForm.nama}" dibuat.`); }
      setPolaForm(null); load();
    } catch (err) { setError(errMsg(err)); }
  }

  async function ubahAktifPola(p: JamKerja, aktif: boolean) {
    if (!aktif) {
      const ok = window.confirm(
        `Nonaktifkan pola "${p.nama}"?\n\nPola TIDAK dihapus: pola tidak bisa dipasang ke roster baru, ` +
        `tetapi roster lama tetap dihormati dan riwayat absensi yang memakai snapshot pola ini tidak berubah.`);
      if (!ok) return;
    }
    try {
      await api.put(`/jam-kerja/${p.id}/status`, { aktif });
      setNotice(aktif ? `Pola "${p.nama}" diaktifkan kembali.` : `Pola "${p.nama}" dinonaktifkan.`);
      load();
    } catch (err) { setError(errMsg(err)); }
  }

  async function pasangRoster(e: React.FormEvent) {
    e.preventDefault();
    if (!rosterForm.karyawan_id || !rosterForm.tanggal || !rosterForm.jam_kerja_id) {
      setError("Pilih karyawan, tanggal, dan shift untuk memasang roster."); return;
    }
    try {
      const r = await api.post<Roster>("/roster", rosterForm);
      setNotice(`Roster ${r.karyawan_nama} pada ${r.tanggal} = ${r.jam_kerja_nama} (bila tanggal itu sudah ada jadwal, shift-nya diganti).`);
      load();
    } catch (err) { setError(errMsg(err)); }
  }

  async function hapusRoster(r: Roster) {
    const ok = window.confirm(`Hapus roster ${r.karyawan_nama} pada ${r.tanggal} (${r.jam_kerja_nama})?\n\nRoster adalah jadwal ke depan dan boleh dihapus; riwayat absensi yang sudah tercatat tidak terpengaruh.`);
    if (!ok) return;
    try { await api.requestDelete(`/roster/${r.id}`); setNotice("Roster terhapus."); load(); }
    catch (err) { setError(errMsg(err)); }
  }

  async function aksi(kind: "checkin" | "checkout") {
    if (!selected) { setError("Pilih karyawan terlebih dahulu."); return; }
    // Check-in: coba ambil geolocation perangkat (maks 3 detik).
    // Izin ditolak / tidak tersedia TIDAK menghalangi check-in —
    // backend menandainya TANPA_LOKASI. Server sendiri yang
    // memutuskan fitur lokasi aktif (parameter kantor.*).
    let coords: { lat: number; long: number } | null = null;
    if (kind === "checkin" && typeof navigator !== "undefined" && navigator.geolocation) {
      coords = await new Promise((resolve) => {
        const timer = setTimeout(() => resolve(null), 3000);
        navigator.geolocation.getCurrentPosition(
          (pos) => { clearTimeout(timer); resolve({ lat: pos.coords.latitude, long: pos.coords.longitude }); },
          () => { clearTimeout(timer); resolve(null); },
          { timeout: 2800, maximumAge: 60000 },
        );
      });
    }
    try {
      await api.post(`/absensi/${kind}`, { karyawan_id: selected, ...(coords ? { lat: coords.lat, long: coords.long } : {}) });
      setNotice(kind === "checkin" ? "Check-in berhasil dicatat." : "Check-out berhasil dicatat.");
      load();
    } catch (e) { setError(errMsg(e)); }
  }

  // kelompokkan per tanggal untuk tampilan timeline
  const perTanggal = new Map<string, Absensi[]>();
  list.forEach((a) => {
    const arr = perTanggal.get(a.tanggal) || [];
    arr.push(a); perTanggal.set(a.tanggal, arr);
  });

  // Baris absensi MILIK akun login untuk hari ini (panel online).
  const sekarang = new Date();
  const hariIniStr = `${sekarang.getFullYear()}-${String(sekarang.getMonth() + 1).padStart(2, "0")}-${String(sekarang.getDate()).padStart(2, "0")}`;
  const barisKu = user?.karyawan_id ? list.find((a) => a.karyawan_id === user.karyawan_id && a.tanggal === hariIniStr) : undefined;

  return (
    <AppShell>
      <PageHead title="Absensi" sub="Rekap kehadiran dan pencatatan masuk / pulang." />
      <ErrorBox error={error} />
      {notice && <div className="notice">✅ {notice}</div>}

      {isKaryawan && user?.karyawan_id && (
        <PanelAbsensiOnline
          barisHariIni={barisKu}
          onError={(msg) => setError(msg)}
          onBerhasil={(a, mode) => {
            setError("");
            setNotice(mode === "masuk"
              ? `Absen masuk tercatat pukul ${a.jam_masuk} — status ${a.status}${a.penanda_lokasi ? `, lokasi: ${labelPenanda(a.penanda_lokasi)}` : ""}.`
              : `Absen keluar tercatat pukul ${a.jam_keluar}.`);
            load();
          }}
        />
      )}

      {!isKaryawan && (
      <div className="card" style={{ marginBottom: 18 }}>
        <h2 style={{ marginTop: 0 }}>Catat Kehadiran</h2>
        <div className="toolbar" style={{ marginBottom: 0 }}>
          <div style={{ flex: 1, minWidth: 220 }}>
            <label>Karyawan</label>
            <select value={selected} onChange={(e) => setSelected(Number(e.target.value))}>
              {karyawan.map((k) => <option key={k.id} value={k.id}>{k.nama} — {k.divisi}{k.status === "Nonaktif" ? " (Nonaktif)" : ""}</option>)}
            </select>
          </div>
          <button className="btn olive" onClick={() => aksi("checkin")}>⏰ Check-in</button>
          <button className="btn mustard" onClick={() => aksi("checkout")}>🏁 Check-out</button>
        </div>
      </div>
      )}

      <div className="card" style={{ marginBottom: 18 }}>
        <div className="pagehead" style={{ marginBottom: 8 }}>
          <div>
            <h2 style={{ margin: 0 }}>Jam Kerja — Tetap &amp; Shift</h2>
            <p style={{ margin: "4px 0 0", fontSize: 14 }}>
              Check-in mengikuti jadwal yang berlaku: <b>roster shift mengalahkan pola tetap</b>.
              Terlambat dihitung dari jam masuk jadwal + toleransi. Di luar hari kerja pola tetap, kehadiran tetap dicatat dan diberi keterangan.
              Setiap catatan absensi menyimpan <b>snapshot jadwalnya</b>, jadi perubahan pola tidak mengubah riwayat.
            </p>
          </div>
          {canManage && <button className="btn" onClick={() => setPolaForm({ ...POLA_KOSONG })}>+ Pola Baru</button>}
        </div>

        {pola.length === 0 ? <div className="empty">Belum ada pola jam kerja.</div> : (
          <div style={{ overflowX: "auto" }}>
            <table>
              <thead><tr><th>Nama Pola</th><th>Tipe</th><th>Jam Masuk</th><th>Jam Keluar</th><th>Lintas Hari</th><th>Toleransi</th><th>Hari Kerja</th><th>Status</th>{canManage && <th>Aksi</th>}</tr></thead>
              <tbody>
                {pola.map((p) => (
                  <tr key={p.id}>
                    <td><b>{p.nama}</b></td>
                    <td>{p.tipe === "TETAP" ? "Tetap (fixed)" : "Shift"}</td>
                    <td>{p.jam_masuk}</td><td>{p.jam_keluar}</td>
                    <td>{p.lintas_hari ? "Ya" : "Tidak"}</td>
                    <td>{p.toleransi_menit} mnt</td>
                    <td>{p.tipe === "TETAP" ? labelHari(p.hari_kerja) : "—"}</td>
                    <td><span className={`chip ${p.aktif ? "aktif" : "nonaktif"}`}>{p.aktif ? "Aktif" : "Nonaktif"}</span></td>
                    {canManage && (
                      <td>
                        <div className="rowflex">
                          <button className="btn small mustard" onClick={() => setPolaForm({ ...p })}>Edit</button>
                          {p.aktif
                            ? <button className="btn small brick" onClick={() => ubahAktifPola(p, false)}>Nonaktifkan</button>
                            : <button className="btn small olive" onClick={() => ubahAktifPola(p, true)}>Aktifkan</button>}
                        </div>
                      </td>
                    )}
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        )}
        {!canManage && <p style={{ fontSize: 13 }}>Mengatur pola jam kerja &amp; roster hanya dapat dilakukan Admin HR atau Manajer.</p>}

        <h3 style={{ marginTop: 24 }}>Roster Shift</h3>
        {canManage && (
          <form onSubmit={pasangRoster}>
            <div className="toolbar">
              <div style={{ flex: 1, minWidth: 200 }}>
                <label>Karyawan</label>
                <select value={rosterForm.karyawan_id || ""} onChange={(e) => setRosterForm({ ...rosterForm, karyawan_id: Number(e.target.value) })}>
                  <option value="">— pilih karyawan —</option>
                  {karyawan.filter((k) => k.status !== "Nonaktif").map((k) => <option key={k.id} value={k.id}>{k.nama} — {k.divisi}</option>)}
                </select>
              </div>
              <div>
                <label>Tanggal</label>
                <input type="date" value={rosterForm.tanggal} onChange={(e) => setRosterForm({ ...rosterForm, tanggal: e.target.value })} />
              </div>
              <div>
                <label>Shift (aktif)</label>
                <select value={rosterForm.jam_kerja_id || ""} onChange={(e) => setRosterForm({ ...rosterForm, jam_kerja_id: Number(e.target.value) })}>
                  <option value="">— pilih shift —</option>
                  {pola.filter((p) => p.tipe === "SHIFT" && p.aktif).map((p) => <option key={p.id} value={p.id}>{p.nama} ({p.jam_masuk}–{p.jam_keluar})</option>)}
                </select>
              </div>
              <button className="btn olive" type="submit">Pasang Roster</button>
            </div>
          </form>
        )}
        {roster.length === 0 ? <div className="empty">Belum ada roster. Karyawan tanpa roster mengikuti pola tetap.</div> : (
          <div style={{ overflowX: "auto" }}>
            <table>
              <thead><tr><th>Tanggal</th><th>Karyawan</th><th>Shift</th>{canManage && <th>Aksi</th>}</tr></thead>
              <tbody>
                {roster.map((r) => (
                  <tr key={r.id}>
                    <td>{r.tanggal}</td><td><b>{r.karyawan_nama}</b></td><td>{r.jam_kerja_nama}</td>
                    {canManage && <td><button className="btn small brick" onClick={() => hapusRoster(r)}>Hapus Jadwal</button></td>}
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        )}
      </div>

      {polaForm && (
        <div className="modal-bg" role="dialog" aria-modal="true">
          <div className="modal">
            <h2 style={{ marginTop: 0 }}>{polaForm.id ? "Edit Pola Jam Kerja" : "Pola Jam Kerja Baru"}</h2>
            <form onSubmit={simpanPola}>
              <div className="formgrid">
                <div className="full"><label>Nama Pola</label><input required value={polaForm.nama || ""} onChange={(e) => setPolaForm({ ...polaForm, nama: e.target.value })} placeholder="cth. Shift Senja" /></div>
                <div><label>Tipe</label>
                  <select value={polaForm.tipe || "SHIFT"} onChange={(e) => setPolaForm({ ...polaForm, tipe: e.target.value })}>
                    <option value="TETAP">TETAP — pola perusahaan (fixed)</option>
                    <option value="SHIFT">SHIFT — dipasang lewat roster</option>
                  </select>
                </div>
                <div><label>Toleransi Terlambat (menit)</label>
                  <input type="number" min={0} max={120} value={polaForm.toleransi_menit ?? 0} onChange={(e) => setPolaForm({ ...polaForm, toleransi_menit: Number(e.target.value) })} />
                </div>
                <div><label>Jam Masuk</label><input type="time" required value={polaForm.jam_masuk || ""} onChange={(e) => setPolaForm({ ...polaForm, jam_masuk: e.target.value })} /></div>
                <div><label>Jam Keluar</label><input type="time" required value={polaForm.jam_keluar || ""} onChange={(e) => setPolaForm({ ...polaForm, jam_keluar: e.target.value })} /></div>
                {polaForm.tipe === "SHIFT" && (
                  <div className="full">
                    <label>
                      <input type="checkbox" checked={!!polaForm.lintas_hari} onChange={(e) => setPolaForm({ ...polaForm, lintas_hari: e.target.checked })} style={{ width: "auto", marginRight: 8 }} />
                      Lintas hari (shift malam menyeberang tengah malam, cth. 23:00–07:00)
                    </label>
                  </div>
                )}
                {polaForm.tipe === "TETAP" && (
                  <div className="full"><label>Hari Kerja (1=Senin … 7=Minggu, pisah koma)</label>
                    <input value={polaForm.hari_kerja || ""} onChange={(e) => setPolaForm({ ...polaForm, hari_kerja: e.target.value })} placeholder="1,2,3,4,5" />
                  </div>
                )}
              </div>
              <div className="rowflex" style={{ marginTop: 16 }}>
                <button className="btn" type="submit">Simpan</button>
                <button className="btn ghost" type="button" onClick={() => setPolaForm(null)}>Batal</button>
              </div>
            </form>
          </div>
        </div>
      )}

      <div className="card">
        <h2 style={{ marginTop: 0 }}>Rekap Absensi</h2>
        {list.length === 0 ? <div className="empty">Belum ada catatan absensi.</div> : (
          <div style={{ overflowX: "auto" }}>
            <table>
              <thead><tr><th>Tanggal</th><th>Karyawan</th><th>Divisi</th><th>Jam Masuk</th><th>Jam Keluar</th><th>Status</th><th>Foto</th><th>Jadwal (snapshot)</th><th>Lembur (jam)</th><th>Lokasi</th><th>Keterangan</th></tr></thead>
              <tbody>
                {list.map((a) => (
                  <tr key={a.id}>
                    <td>{a.tanggal}</td><td><b>{a.karyawan_nama}</b></td><td>{a.divisi}</td>
                    <td>{a.jam_masuk || "—"}</td><td>{a.jam_keluar || "—"}</td>
                    <td><span className={`chip ${chipClass(a.status)}`}>{a.status}</span></td>
                    <td>
                      {(a.foto_masuk_url || a.foto_keluar_url) ? (
                        <div className="rowflex" style={{ gap: 8 }}>
                          {a.foto_masuk_url && (
                            <span style={{ textAlign: "center" }}>
                              <FotoKecil path={a.foto_masuk_url} label={`Foto masuk — ${a.karyawan_nama}, ${a.tanggal}`} onBuka={(path, label) => setFotoBesar({ path, label })} />
                              <div style={{ fontSize: 10 }}>Masuk</div>
                            </span>
                          )}
                          {a.foto_keluar_url && (
                            <span style={{ textAlign: "center" }}>
                              <FotoKecil path={a.foto_keluar_url} label={`Foto keluar — ${a.karyawan_nama}, ${a.tanggal}`} onBuka={(path, label) => setFotoBesar({ path, label })} />
                              <div style={{ fontSize: 10 }}>Keluar</div>
                            </span>
                          )}
                        </div>
                      ) : "—"}
                    </td>
                    <td>{a.jadwal_nama ? `${a.jadwal_nama} (${a.jadwal_masuk || "—"}–${a.jadwal_keluar || "—"})` : "—"}</td>
                    <td>{a.lembur_jam ?? 0}</td>
                    <td>{a.penanda_lokasi ? <span className={`chip ${a.penanda_lokasi === "DALAM_RADIUS" ? "disetujui" : a.penanda_lokasi === "LUAR_RADIUS" ? "ditolak" : "menunggu"}`}>{a.penanda_lokasi === "DALAM_RADIUS" ? "📍 Dalam Radius" : a.penanda_lokasi === "LUAR_RADIUS" ? "📍 Luar Radius" : "📍 Tanpa Lokasi"}{a.jarak_meter != null ? ` (${Math.round(a.jarak_meter)} m)` : ""}</span> : "—"}{a.lokasi_lat != null && a.lokasi_long != null ? <>{" "}<a href={`https://www.google.com/maps?q=${a.lokasi_lat},${a.lokasi_long}`} target="_blank" rel="noreferrer">🗺️ Peta</a></> : ""}</td>
                    <td>{a.keterangan || "—"}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        )}

        {perTanggal.size > 0 && (
          <>
            <h3 style={{ marginTop: 26 }}>Linimasa per Hari</h3>
            {[...perTanggal.entries()].map(([tgl, items]) => (
              <div key={tgl} style={{ marginBottom: 10 }}>
                <b>📅 {tgl}</b>
                <div className="rowflex" style={{ marginTop: 5 }}>
                  {items.map((a) => (
                    <span key={a.id} className={`chip ${chipClass(a.status)}`}>{a.karyawan_nama}: {a.status}</span>
                  ))}
                </div>
              </div>
            ))}
          </>
        )}
      </div>

      {fotoBesar && <FotoBesar path={fotoBesar.path} label={fotoBesar.label} onTutup={() => setFotoBesar(null)} />}
    </AppShell>
  );
}
