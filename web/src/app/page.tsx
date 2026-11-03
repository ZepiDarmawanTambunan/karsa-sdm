"use client";
import { useEffect } from "react";
import { useRouter } from "next/navigation";
import { useAuth } from "@/store/auth";

export default function Home() {
  const router = useRouter();
  const token = useAuth((s) => s.token);
  useEffect(() => {
    const t = setTimeout(() => router.replace(token ? "/dashboard" : "/login"), 80);
    return () => clearTimeout(t);
  }, [router, token]);
  return <div style={{ padding: 40, fontFamily: "Fraunces, Georgia, serif", fontSize: 22 }}>Memuat KARSA SDM…</div>;
}
