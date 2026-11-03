"use client";
import { useState } from "react";
import { useRouter } from "next/navigation";
import { api, errMsg } from "@/lib/api";
import { useAuth, type User as ApiUser } from "@/store/auth";

const DEMO = [
  { email: "admin@karsa.id", password: "admin123", peran: "Admin HR" },
  { email: "manajer@karsa.id", password: "manajer123", peran: "Manajer" },
  { email: "karyawan@karsa.id", password: "karyawan123", peran: "Karyawan" },
];

export default function LoginPage() {
  const router = useRouter();
  const setAuth = useAuth((s) => s.setAuth);
  const [email, setEmail] = useState("");
  const [password, setPassword] = useState("");
  const [error, setError] = useState("");
  const [loading, setLoading] = useState(false);

  async function submit(e: React.FormEvent) {
    e.preventDefault();
    setError(""); setLoading(true);
    try {
      const res = await api.post<{ token: string; user: ApiUser }>("/auth/login", { email, password });
      setAuth(res.token, res.user);
      router.replace("/dashboard");
    } catch (err) {
      setError(errMsg(err));
    } finally { setLoading(false); }
  }

  return (
    <div className="login-wrap">
      <div style={{ width: "100%", maxWidth: 460 }}>
        <div className="arc" aria-hidden style={{ maxWidth: 460, margin: "0 auto" }} />
        <div className="card login-card" style={{ marginTop: -18, position: "relative" }}>
          <div style={{ display: "flex", justifyContent: "space-between", alignItems: "flex-start" }}>
            <div>
              <h1 style={{ margin: 0, fontSize: 38, fontWeight: 900 }}>KARSA SDM</h1>
              <p style={{ margin: "4px 0 0" }}>Selamat datang kembali, Juragan SDM! 🌞</p>
            </div>
            <div className="stamp">Sejak<br />1974*</div>
          </div>
          <div className="rainbow" aria-hidden style={{ marginTop: 14 }}><i /><i /><i /><i /></div>

          {error && <div className="banner">{error === "Tidak dapat terhubung ke server" ? "⚠️ Tidak dapat terhubung ke server. Pastikan backend berjalan." : `⚠️ ${error}`}</div>}

          <form onSubmit={submit} style={{ display: "grid", gap: 13 }}>
            <div>
              <label htmlFor="email">Email</label>
              <input id="email" type="email" required value={email} onChange={(e) => setEmail(e.target.value)} placeholder="nama@karsa.id" />
            </div>
            <div>
              <label htmlFor="password">Kata Sandi</label>
              <input id="password" type="password" required value={password} onChange={(e) => setPassword(e.target.value)} placeholder="••••••••" />
            </div>
            <button className="btn" type="submit" disabled={loading} style={{ width: "100%", padding: "12px 18px", fontSize: 16 }}>
              {loading ? "Memproses…" : "Masuk →"}
            </button>
          </form>

          <div className="demo" style={{ marginTop: 18 }}>
            <b>Akun demo</b> — klik untuk mengisi otomatis:
            {DEMO.map((d) => (
              <button key={d.email} type="button" onClick={() => { setEmail(d.email); setPassword(d.password); }}>
                {d.email} / {d.password} — {d.peran}
              </button>
            ))}
          </div>
          <p style={{ fontSize: 12, opacity: 0.75, marginBottom: 0 }}>*Tahun fiktif demi gaya retro. KARSA SDM tetap aplikasi modern.</p>
        </div>
      </div>
    </div>
  );
}
