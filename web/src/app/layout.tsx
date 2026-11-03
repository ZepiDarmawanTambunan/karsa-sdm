import type { Metadata } from "next";
import "./globals.css";

export const metadata: Metadata = {
  title: "KARSA SDM — Manajemen Sumber Daya Manusia",
  description: "Website manajemen SDM bergaya retro space-age 70s: karyawan, absensi, cuti, payroll, rekrutmen, dan kinerja.",
};

export default function RootLayout({ children }: { children: React.ReactNode }) {
  return (
    <html lang="id">
      <head>
        <link rel="preconnect" href="https://fonts.googleapis.com" />
        <link rel="preconnect" href="https://fonts.gstatic.com" crossOrigin="anonymous" />
        <link
          href="https://fonts.googleapis.com/css2?family=Fraunces:opsz,wght@9..144,500;9..144,700;9..144,900&display=swap"
          rel="stylesheet"
        />
      </head>
      <body>{children}</body>
    </html>
  );
}
