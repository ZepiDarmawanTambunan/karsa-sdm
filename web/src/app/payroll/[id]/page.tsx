"use client";
import { useCallback, useEffect, useState } from "react";
import { useParams } from "next/navigation";
import Link from "next/link";
import AppShell, { PageHead, ErrorBox } from "@/components/AppShell";
import { api, errMsg, rupiah, type Payroll, type PayrollDetail } from "@/lib/api";

const KELOMPOK: { kunci: string; label: string }[] = [
  { kunci: "PENGHASILAN", label: "Penghasilan" },
  { kunci: "POTONGAN", label: "Potongan" },
  { kunci: "BEBAN_PERUSAHAAN", label: "Beban Perusahaan" },
  { kunci: "INFO", label: "Info" },
];

export default function SlipPayrollPage() {
  const params = useParams();
  const id = String(params?.id || "");
  const [data, setData] = useState<Payroll | null>(null);
  const [error, setError] = useState("");

  const load = useCallback(async () => {
    try { setData(await api.get<Payroll>(`/payroll/${id}`)); setError(""); }
    catch (e) { setError(errMsg(e)); }
  }, [id]);
  useEffect(() => { load(); }, [load]);

  const detail: PayrollDetail[] = data?.detail || [];
  const totalPotongan = detail.filter((d) => d.jenis === "POTONGAN").reduce((s, d) => s + Number(d.jumlah || 0), 0)
    || (data ? Number(data.bpjs_kesehatan || 0) + Number(data.bpjs_ketenagakerjaan || 0) + Number(data.pph21 || 0) : 0);

  return (
    <AppShell>
      <style>{`@media print { .sidebar, .no-print, .pagehead { display: none !important; } .shell { display: block; } .main { padding: 0; } .card { box-shadow: none; } }`}</style>
      <PageHead title="Slip Gaji" sub="Slip gaji resmi per karyawan.">
        <div className="rowflex no-print">
          <Link href="/payroll" className="btn ghost">← Kembali ke Payroll</Link>
          <button className="btn" onClick={() => window.print()}>🖨 Cetak</button>
        </div>
      </PageHead>
      <ErrorBox error={error} />
      {!data && !error && <p>Memuat slip…</p>}
      {data && (
        <div className="card slip-print">
          <div style={{ textAlign: "center", borderBottom: "3px double #3B2314", paddingBottom: 10 }}>
            <h2 style={{ margin: 0, fontSize: 28 }}>KARSA SDM</h2>
            <div>SLIP GAJI KARYAWAN — Periode {data.periode}</div>
          </div>
          <table style={{ marginTop: 14 }}>
            <tbody>
              <tr><td>Nama Karyawan</td><td><b>{data.karyawan_nama}</b></td></tr>
              <tr><td>Divisi</td><td>{data.divisi}</td></tr>
              <tr><td>Jabatan</td><td>{data.jabatan || "—"}</td></tr>
              <tr><td>Periode</td><td>{data.periode}</td></tr>
              <tr><td>Status PTKP</td><td>{data.status_ptkp || "—"}{data.kategori_ter ? ` • Kategori TER ${data.kategori_ter}` : ""}{data.tarif_ter != null ? ` • Tarif TER ${data.tarif_ter}%` : ""}</td></tr>
              <tr><td>Status Pembayaran</td><td>{data.status}</td></tr>
            </tbody>
          </table>

          {detail.length > 0 ? KELOMPOK.map((kel) => {
            const rows = detail.filter((d) => (d.jenis || "").toUpperCase() === kel.kunci).sort((a, b) => a.urutan - b.urutan);
            if (rows.length === 0) return null;
            return (
              <div key={kel.kunci} style={{ marginTop: 18 }}>
                <h3 style={{ margin: "0 0 6px" }}>{kel.label}</h3>
                <table><tbody>
                  {rows.map((d) => <tr key={d.id}><td>{d.nama}{d.keterangan ? <div style={{ fontSize: 12 }}>{d.keterangan}</div> : null}</td><td style={{ textAlign: "right" }}>{kel.kunci === "POTONGAN" ? `-${rupiah(d.jumlah)}` : rupiah(d.jumlah)}</td></tr>)}
                </tbody></table>
              </div>
            );
          }) : (
            <table style={{ marginTop: 14 }}><tbody>
              <tr><td>Gaji Pokok</td><td>{rupiah(data.gaji_pokok)}</td></tr>
              <tr><td>Tunjangan</td><td>{rupiah(data.tunjangan)}</td></tr>
              <tr><td>Potongan BPJS Kesehatan</td><td>-{rupiah(data.bpjs_kesehatan)}</td></tr>
              <tr><td>Potongan BPJS Ketenagakerjaan</td><td>-{rupiah(data.bpjs_ketenagakerjaan)}</td></tr>
              <tr><td>Potongan PPh 21</td><td>-{rupiah(data.pph21)}</td></tr>
            </tbody></table>
          )}

          <table style={{ marginTop: 18 }}><tbody>
            <tr><td>Bruto Pajak</td><td style={{ textAlign: "right" }}>{rupiah(data.bruto_pajak)}</td></tr>
            <tr><td>Total Potongan</td><td style={{ textAlign: "right" }}>-{rupiah(totalPotongan)}</td></tr>
            <tr><td><b>Gaji Bersih Diterima</b></td><td style={{ textAlign: "right" }}><b>{rupiah(data.gaji_bersih)}</b></td></tr>
            <tr><td>Total Beban Perusahaan</td><td style={{ textAlign: "right" }}>{rupiah(data.total_beban_perusahaan)}</td></tr>
          </tbody></table>

          <div style={{ marginTop: 16, fontSize: 13, background: "#FFF6E5", border: "2px solid #3B2314", borderRadius: 12, padding: "10px 14px" }}>
            Catatan: PPh 21 dihitung dengan Tarif Efektif Rata-rata (TER){data.kategori_ter ? ` kategori ${data.kategori_ter}` : ""}{data.tarif_ter != null ? ` sebesar ${data.tarif_ter}%` : ""} dari bruto pajak{data.bulan_terakhir ? "; periode ini adalah bulan terakhir (rekonsiliasi Pasal 17)" : ""}.
            {data.versi_parameter ? ` Versi parameter yang dipakai: ${data.versi_parameter}.` : ""}
            {data.status_ptkp ? ` Status PTKP: ${data.status_ptkp}.` : ""}
          </div>
          <div className="rowflex no-print" style={{ marginTop: 18 }}>
            <button className="btn" onClick={() => window.print()}>🖨 Cetak Slip</button>
            <Link href="/payroll" className="btn ghost">Tutup</Link>
          </div>
        </div>
      )}
    </AppShell>
  );
}
