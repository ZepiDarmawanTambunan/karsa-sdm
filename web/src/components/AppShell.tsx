"use client";
import Link from "next/link";
import { usePathname, useRouter } from "next/navigation";
import { useEffect, useState } from "react";
import { useAuth } from "@/store/auth";
import { API_URL } from "@/lib/api";

const NAV = [
  { href: "/dashboard", label: "Dashboard", ico: "🏠" },
  { href: "/karyawan", label: "Karyawan", ico: "👥" },
  { href: "/absensi", label: "Absensi", ico: "🕐" },
  { href: "/rekap-absensi", label: "Rekap Absensi", ico: "📋" },
  { href: "/cuti", label: "Cuti & Izin", ico: "🌴" },
  { href: "/lembur", label: "Lembur", ico: "🌙" },
  { href: "/perjalanan", label: "Perjalanan Dinas", ico: "🧳" },
  { href: "/kontrak", label: "Kontrak", ico: "📜" },
  { href: "/kalender", label: "Kalender", ico: "📅" },
  { href: "/payroll", label: "Payroll", ico: "💰" },
  { href: "/klaim", label: "Klaim & Kasbon", ico: "🧾" },
  { href: "/thr", label: "THR", ico: "🎁" },
  { href: "/pesangon", label: "Pesangon", ico: "⚖️" },
  { href: "/pelatihan", label: "Pelatihan", ico: "🎓" },
  { href: "/rekap-pajak", label: "Rekap Pajak", ico: "🧮" },
  { href: "/slip-saya", label: "Slip Saya", ico: "🪪" },
  { href: "/rekrutmen", label: "Rekrutmen", ico: "🎯" },
  { href: "/kinerja", label: "Kinerja", ico: "⭐" },
  { href: "/referensi", label: "Referensi Desain", ico: "🎨" },
];
// Menu Pengguna (manajemen akun) hanya tampil untuk Admin HR —
// backend tetap penegak sebenarnya (peran lain menerima 403).
const NAV_ADMIN = [
  { href: "/pengguna", label: "Pengguna", ico: "🔑" },
  { href: "/parameter", label: "Parameter", ico: "⚙️" },
  { href: "/audit", label: "Audit Log", ico: "🛡️" },
];

export default function AppShell({ children }: { children: React.ReactNode }) {
  const pathname = usePathname();
  const router = useRouter();
  const { token, user, logout } = useAuth();
  const [ready, setReady] = useState(false);
  const [offline, setOffline] = useState(false);

  useEffect(() => {
    // zustand persist perlu hidrasi dulu sebelum memutuskan redirect
    const t = setTimeout(() => setReady(true), 60);
    return () => clearTimeout(t);
  }, []);

  useEffect(() => {
    if (ready && !token) router.replace("/login");
  }, [ready, token, router]);

  useEffect(() => {
    if (!token) return;
    let cancelled = false;
    fetch(`${API_URL}/dashboard`, { headers: { Authorization: `Bearer ${token}` } })
      .then(() => { if (!cancelled) setOffline(false); })
      .catch(() => { if (!cancelled) setOffline(true); });
    return () => { cancelled = true; };
  }, [token, pathname]);

  if (!ready || !token) {
    return <div style={{ padding: 40, fontFamily: "Fraunces, Georgia, serif", fontSize: 22 }}>Memuat KARSA SDM…</div>;
  }

  return (
    <div className="shell">
      <aside className="sidebar">
        <div>
          <div className="brand">KARSA <span>SDM</span></div>
          <div className="tagline">Manajemen SDM • Est. 1974*</div>
          <div className="rainbow" aria-hidden><i /><i /><i /><i /></div>
        </div>
        {NAV.map((n) => (
          <Link key={n.href} href={n.href} className={`navlink ${pathname === n.href ? "active" : ""}`}>
            <span>{n.ico}</span> {n.label}
          </Link>
        ))}
        {user?.peran === "Admin HR" && NAV_ADMIN.map((n) => (
          <Link key={n.href} href={n.href} className={`navlink ${pathname === n.href ? "active" : ""}`}>
            <span>{n.ico}</span> {n.label}
          </Link>
        ))}
        <div className="userbox">
          <div style={{ fontWeight: 800 }}>{user?.nama || "Pengguna"}</div>
          <div style={{ opacity: 0.85 }}>{user?.email}</div>
          <div style={{ margin: "2px 0 10px" }}>Peran: <b>{user?.peran}</b></div>
          <button className="btn small mustard" onClick={() => { logout(); router.replace("/login"); }}>
            Keluar
          </button>
        </div>
      </aside>
      <main className="main">
        {offline && <div className="banner">⚠️ Tidak dapat terhubung ke server. Periksa apakah backend KARSA SDM sedang berjalan.</div>}
        {children}
      </main>
    </div>
  );
}

export function PageHead({ title, sub, children }: { title: string; sub?: string; children?: React.ReactNode }) {
  return (
    <div className="pagehead">
      <div>
        <h1>{title}</h1>
        {sub && <p>{sub}</p>}
      </div>
      {children}
    </div>
  );
}

export function ErrorBox({ error }: { error: string }) {
  if (!error) return null;
  return <div className="banner">⚠️ {error}</div>;
}
