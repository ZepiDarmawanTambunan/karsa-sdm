"use client";
import { useCallback, useEffect, useState } from "react";
import Link from "next/link";
import AppShell, { PageHead, ErrorBox } from "@/components/AppShell";
import { api, asList, errMsg, rupiah, type Payroll } from "@/lib/api";
import { useAuth } from "@/store/auth";

export default function SlipSayaPage() {
  const user = useAuth((s) => s.user);
  const [list, setList] = useState<Payroll[]>([]);
  const [error, setError] = useState("");

  const load = useCallback(async () => {
    try { setList(asList<Payroll>(await api.get("/payroll/saya"))); setError(""); }
    catch (e) { setError(errMsg(e)); }
  }, []);
  useEffect(() => { load(); }, [load]);

  return (
    <AppShell>
      <PageHead title="Slip Saya" sub={`Slip gaji milik akun Anda${user?.nama ? ` (${user.nama})` : ""}. Hanya slip karyawan yang tertaut ke akun ini yang tampil.`} />
      <ErrorBox error={error} />
      <div className="card">
        {list.length === 0 && !error ? <div className="empty">Belum ada slip gaji untuk akun Anda. Bila akun belum tertaut ke data karyawan, minta Admin HR menautkannya lewat halaman Pengguna.</div> : (
          <div style={{ overflowX: "auto" }}><table>
            <thead><tr><th>Periode</th><th>Gaji Pokok</th><th>Tunjangan</th><th>BPJS Kes.</th><th>BPJS TK</th><th>PPh 21</th><th>Gaji Bersih</th><th>Status</th><th>Aksi</th></tr></thead>
            <tbody>{list.map((p) => (
              <tr key={p.id}>
                <td><b>{p.periode}</b></td>
                <td>{rupiah(p.gaji_pokok)}</td><td>{rupiah(p.tunjangan)}</td>
                <td>-{rupiah(p.bpjs_kesehatan)}</td><td>-{rupiah(p.bpjs_ketenagakerjaan)}</td>
                <td>-{rupiah(p.pph21)}</td><td><b>{rupiah(p.gaji_bersih)}</b></td>
                <td><span className={`chip ${p.status === "Terbayar" ? "terbayar" : "menunggu"}`}>{p.status}</span></td>
                <td><Link href={`/payroll/${p.id}`} className="btn small mustard">Buka Slip</Link></td>
              </tr>
            ))}</tbody>
          </table></div>
        )}
      </div>
    </AppShell>
  );
}
