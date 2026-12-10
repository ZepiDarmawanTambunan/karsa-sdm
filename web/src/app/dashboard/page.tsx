"use client";
import { useCallback, useEffect, useState } from "react";
import AppShell, { PageHead, ErrorBox } from "@/components/AppShell";
import { api, asList, errMsg, type DashboardData } from "@/lib/api";

export default function DashboardPage() {
  const [data, setData] = useState<DashboardData | null>(null);
  const [error, setError] = useState("");
  const [notice, setNotice] = useState("");

  const load = useCallback(async () => {
    try { setData(await api.get<DashboardData>("/dashboard")); setError(""); }
    catch (e) { setError(errMsg(e)); }
  }, []);
  useEffect(() => { load(); }, [load]);

  async function putuskan(id: number, status: "Disetujui" | "Ditolak") {
    try {
      await api.put(`/cuti/${id}/status`, { status });
      setNotice(`Pengajuan #${id} berhasil ${status === "Disetujui" ? "disetujui" : "ditolak"}.`);
      load();
    } catch (e) { setError(errMsg(e)); }
  }

  const maxBar = Math.max(1, ...(data?.grafik_kehadiran || []).map((g) => Math.max(g.hadir, g.terlambat, g.izin, g.dinas || 0)));

  return (
    <AppShell>
      <PageHead title="Dashboard" sub="Ringkasan SDM hari ini — sekilas, jelas, bergaya." />
      <ErrorBox error={error} />
      {notice && <div className="notice">✅ {notice}</div>}
      {!data && !error && <p>Memuat data…</p>}
      {data && (
        <>
          <div className="grid stats" style={{ marginBottom: 18 }}>
            {[
              { ico: "👥", num: data.total_karyawan, lbl: "Total Karyawan" },
              { ico: "✅", num: data.hadir_hari_ini, lbl: "Hadir Hari Ini" },
              { ico: "🌴", num: data.sedang_cuti, lbl: "Sedang Cuti" },
              { ico: "🎯", num: data.lowongan_aktif, lbl: "Lowongan Aktif" },
              { ico: "📬", num: data.pengajuan_menunggu_jumlah, lbl: "Pengajuan Menunggu" },
            ].map((s) => (
              <div className="card stat" key={s.lbl}>
                <div className="ico">{s.ico}</div>
                <div className="num">{s.num ?? 0}</div>
                <div className="lbl">{s.lbl}</div>
              </div>
            ))}
          </div>

          <div className="grid two" style={{ marginBottom: 18 }}>
            <div className="card">
              <h2 style={{ marginTop: 0 }}>Grafik Kehadiran Mingguan</h2>
              {asList(data.grafik_kehadiran).length === 0 ? <div className="empty">Belum ada data kehadiran.</div> : (
                <>
                  <div className="bars">
                    {data.grafik_kehadiran.map((g, i) => (
                      <div className="barcol" key={i}>
                        <b>{g.hadir}</b>
                        <div style={{ display: "flex", gap: 3, alignItems: "flex-end", height: 120 }}>
                          <div className="bar" style={{ height: `${Math.max(4, (g.hadir / maxBar) * 110)}px`, width: 22 }} title={`Hadir: ${g.hadir}`} />
                          <div className="bar late" style={{ height: `${Math.max(4, (g.terlambat / maxBar) * 110)}px`, width: 22 }} title={`Terlambat: ${g.terlambat}`} />
                          <div className="bar dinas" style={{ height: `${Math.max(4, ((g.dinas || 0) / maxBar) * 110)}px`, width: 22 }} title={`Dinas: ${g.dinas || 0}`} />
                        </div>
                        <small>{g.hari || g.tanggal}</small>
                      </div>
                    ))}
                  </div>
                  <p style={{ fontSize: 12.5, marginBottom: 0 }}>🟧 Hadir &nbsp; 🟨 Terlambat &nbsp; 🟦 Dinas &nbsp; (izin tercatat di rekap Absensi)</p>
                </>
              )}
            </div>

            <div className="card">
              <h2 style={{ marginTop: 0 }}>Onboarding Karyawan Baru</h2>
              {asList(data.onboarding).length === 0 ? <div className="empty">Tidak ada onboarding berjalan.</div> :
                data.onboarding.map((o) => (
                  <div key={o.id} style={{ marginBottom: 14 }}>
                    <div style={{ display: "flex", justifyContent: "space-between" }}>
                      <b>{o.nama}</b><span>{o.tahap_persen}%</span>
                    </div>
                    <div className="progress"><i style={{ width: `${o.tahap_persen}%` }} /></div>
                    <small>{o.tugas}</small>
                  </div>
                ))}
            </div>
          </div>

          <div className="grid two">
            <div className="card">
              <h2 style={{ marginTop: 0 }}>Persetujuan Cuti Menunggu</h2>
              {asList(data.persetujuan_menunggu).length === 0 ? <div className="empty">Tidak ada pengajuan cuti menunggu. 🎉</div> :
                data.persetujuan_menunggu.map((c) => (
                  <div key={c.id} style={{ borderBottom: "1.5px solid rgba(59,35,20,.18)", padding: "10px 0" }}>
                    <b>{c.karyawan_nama || `Karyawan #${c.karyawan_id}`}</b> — {c.jenis}
                    <div style={{ fontSize: 13 }}>{c.tanggal_mulai} s.d. {c.tanggal_selesai} • {c.alasan}</div>
                    <div className="rowflex" style={{ marginTop: 7 }}>
                      <button className="btn small olive" onClick={() => putuskan(c.id, "Disetujui")}>Setujui</button>
                      <button className="btn small brick" onClick={() => putuskan(c.id, "Ditolak")}>Tolak</button>
                    </div>
                  </div>
                ))}
            </div>

            <div className="card">
              <h2 style={{ marginTop: 0 }}>Kontrak Akan Berakhir</h2>
              {asList(data.kontrak_segera_berakhir || []).length === 0 ? <div className="empty">Tidak ada kontrak yang akan berakhir dalam 30 hari.</div> :
                (data.kontrak_segera_berakhir || []).map((k) => (
                  <div key={k.id} style={{ borderBottom: "1.5px solid rgba(59,35,20,.18)", padding: "10px 0" }}>
                    <b>{k.karyawan_nama}</b> — {k.nomor_kontrak} ({k.jenis})
                    <div style={{ fontSize: 13 }}>Berakhir: {k.tanggal_selesai || "—"}</div>
                    <div style={{ marginTop: 6 }}>
                      {k.sisa_hari != null && k.sisa_hari <= 7 ? <span className="chip ditolak">H-7 • {k.sisa_hari} hari lagi</span>
                        : k.sisa_hari != null && k.sisa_hari <= 30 ? <span className="chip menunggu">H-30 • {k.sisa_hari} hari lagi</span>
                        : k.sisa_hari != null ? <span className="chip default">{k.sisa_hari} hari lagi</span> : null}
                    </div>
                  </div>
                ))}
            </div>

            <div className="card">
              <h2 style={{ marginTop: 0 }}>SP Aktif</h2>
              {asList(data.sp_aktif || []).length === 0 ? <div className="empty">Tidak ada surat peringatan yang masih berlaku.</div> :
                (data.sp_aktif || []).map((s) => (
                  <div key={s.id} style={{ borderBottom: "1.5px solid rgba(59,35,20,.18)", padding: "10px 0" }}>
                    <b>{s.karyawan_nama}</b> — <span className="chip menunggu">{s.tingkat}</span>
                    <div style={{ fontSize: 13 }}>{s.alasan}</div>
                    <div style={{ fontSize: 13 }}>Berlaku s.d. {s.berlaku_sampai}</div>
                  </div>
                ))}
            </div>

            <div className="card">
              <h2 style={{ marginTop: 0 }}>Di Bawah Upah Minimum</h2>
              {asList(data.karyawan_di_bawah_umk || []).length === 0 ? <div className="empty">Semua gaji pokok karyawan aktif sudah memenuhi upah minimum wilayahnya. 🎉</div> :
                (data.karyawan_di_bawah_umk || []).map((p) => (
                  <div key={p.karyawan_id} style={{ borderBottom: "1.5px solid rgba(59,35,20,.18)", padding: "10px 0" }}>
                    <b>{p.karyawan_nama}</b> ({p.divisi})
                    <div style={{ fontSize: 13 }}>Gaji pokok {new Intl.NumberFormat("id-ID", { style: "currency", currency: "IDR", maximumFractionDigits: 0 }).format(p.gaji_pokok)} &lt; upah minimum {p.wilayah_label} {p.tahun}: {new Intl.NumberFormat("id-ID", { style: "currency", currency: "IDR", maximumFractionDigits: 0 }).format(p.upah_minimum)}</div>
                  </div>
                ))}
            </div>

            <div className="card">
              <h2 style={{ marginTop: 0 }}>Karyawan per Cabang</h2>
              {asList(data.per_cabang || []).length === 0 ? <div className="empty">Belum ada data cabang.</div> :
                (data.per_cabang || []).map((c) => (
                  <div key={c.nama} style={{ borderBottom: "1.5px solid rgba(59,35,20,.18)", padding: "10px 0" }}>
                    <b>{c.nama}</b>
                    <div style={{ fontSize: 13 }}>{c.jumlah} karyawan aktif</div>
                  </div>
                ))}
            </div>

            <div className="card">
              <h2 style={{ marginTop: 0 }}>Sertifikat Mendekati Kedaluwarsa</h2>
              {asList(data.sertifikat_mendekati || []).length === 0 ? <div className="empty">Tidak ada sertifikat yang kedaluwarsa dalam 60 hari ke depan.</div> :
                (data.sertifikat_mendekati || []).map((p) => (
                  <div key={p.id} style={{ borderBottom: "1.5px solid rgba(59,35,20,.18)", padding: "10px 0" }}>
                    <b>{p.karyawan_nama}</b> — {p.nama_pelatihan}
                    <div style={{ fontSize: 13 }}>Berlaku s.d. {p.berlaku_sampai} <span className="chip menunggu">≤ 60 hari</span></div>
                  </div>
                ))}
            </div>

            <div className="card">
              <h2 style={{ marginTop: 0 }}>Jadwal Wawancara</h2>
              {asList(data.jadwal_wawancara).length === 0 ? <div className="empty">Tidak ada wawancara terjadwal.</div> :
                data.jadwal_wawancara.map((w) => (
                  <div key={w.id} style={{ borderBottom: "1.5px solid rgba(59,35,20,.18)", padding: "10px 0" }}>
                    <b>{w.kandidat_nama}</b> — {w.posisi}
                    <div style={{ fontSize: 13 }}>🕐 {w.waktu}</div>
                  </div>
                ))}
            </div>
          </div>
        </>
      )}
    </AppShell>
  );
}
