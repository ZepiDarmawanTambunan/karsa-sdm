"use client";
import { useCallback, useEffect, useState } from "react";
import AppShell, { PageHead, ErrorBox } from "@/components/AppShell";
import { api, asList, errMsg, type AuditLog } from "@/lib/api";
import { useAuth } from "@/store/auth";

export default function AuditPage() {
  const user = useAuth((s) => s.user);
  const isAdminHR = (user?.peran || "") === "Admin HR";
  const [rows, setRows] = useState<AuditLog[]>([]);
  const [entitasList, setEntitasList] = useState<string[]>([]);
  const [entitas, setEntitas] = useState("");
  const [cari, setCari] = useState("");
  const [error, setError] = useState("");

  const load = useCallback(async () => {
    if (!isAdminHR) return;
    try {
      const params = new URLSearchParams();
      if (entitas) params.set("entitas", entitas);
      if (cari) params.set("cari", cari);
      setRows(asList<AuditLog>(await api.get(`/audit?${params.toString()}`)));
      setError("");
    } catch (e) { setError(errMsg(e)); }
  }, [isAdminHR, entitas, cari]);
  useEffect(() => { load(); }, [load]);
  useEffect(() => {
    if (!isAdminHR) return;
    (async () => { try { setEntitasList(asList<string>(await api.get("/audit/entitas"))); } catch { /* abaikan */ } })();
  }, [isAdminHR]);

  if (!isAdminHR) {
    return (
      <AppShell>
        <PageHead title="Audit Log" sub="Jejak aksi penting di sistem." />
        <div className="card"><div className="empty">Halaman ini hanya dapat diakses oleh Admin HR. Peran Anda saat ini: <b>{user?.peran || "—"}</b>.</div></div>
      </AppShell>
    );
  }

  return (
    <AppShell>
      <PageHead title="Audit Log" sub="Jejak aksi penting (parameter, karyawan, akun, payroll, persetujuan, komponen, kontrak, klaim, kasbon, impor). Penulisan audit tidak pernah menggagalkan aksi utama." />
      <ErrorBox error={error} />
      <div className="card">
        <div className="toolbar">
          <div>
            <label>Entitas</label>
            <select value={entitas} onChange={(e) => setEntitas(e.target.value)}>
              <option value="">Semua Entitas</option>
              {entitasList.map((e) => <option key={e} value={e}>{e}</option>)}
            </select>
          </div>
          <div style={{ flex: 1, minWidth: 220 }}>
            <label>Cari teks (ringkasan / pelaku / aksi)</label>
            <input value={cari} onChange={(e) => setCari(e.target.value)} placeholder="Ketik untuk mencari…" />
          </div>
        </div>
        {rows.length === 0 ? <div className="empty">Belum ada catatan audit yang cocok.</div> : (
          <div style={{ overflowX: "auto" }}><table>
            <thead><tr><th>Waktu</th><th>Pelaku</th><th>Aksi</th><th>Entitas</th><th>Ringkasan</th></tr></thead>
            <tbody>{rows.map((r) => (
              <tr key={r.id}>
                <td style={{ whiteSpace: "nowrap" }}>{r.dibuat_pada.replace("T", " ")}</td>
                <td>{r.pengguna_snapshot || "—"}</td>
                <td><b>{r.aksi}</b></td>
                <td>{r.entitas}{r.entitas_id ? ` #${r.entitas_id}` : ""}</td>
                <td>{r.ringkasan}</td>
              </tr>
            ))}</tbody>
          </table></div>
        )}
      </div>
    </AppShell>
  );
}
