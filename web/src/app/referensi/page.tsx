import AppShell, { PageHead } from "@/components/AppShell";

const SUMBER = [
  { platform: "Behance", nama: "Finova", ket: "Dashboard keuangan/HR dengan kartu statistik besar, tipografi tegas, dan hierarki angka yang jelas — acuan keterbacaan kartu statistik KARSA." },
  { platform: "Behance", nama: "ProDeel", ket: "Platform HR & payroll global; acuan penyajian komponen gaji, status pembayaran, dan alur persetujuan yang ringkas." },
  { platform: "Behance", nama: "Nixeo", ket: "Konsep dashboard SDM dengan navigasi samping yang kuat dan panel ringkasan tim — acuan struktur sidebar dan ringkasan per divisi." },
  { platform: "Dribbble", nama: "TimeTrack", ket: "Aplikasi pelacak waktu/absensi; acuan tampilan rekap kehadiran, chip status, dan grafik batang mingguan." },
  { platform: "Dribbble", nama: "Crextio / Nixtio", ket: "Shot dashboard HR yang populer dengan kartu membulat dan palet hangat; acuan radius kartu besar dan nuansa ramah pada antarmuka SDM." },
];

const PALET = [
  { nama: "Krem Latar", hex: "#FFF6E5" },
  { nama: "Oranye Bakar", hex: "#E85D26" },
  { nama: "Mustard", hex: "#E9B44C" },
  { nama: "Cokelat Tua", hex: "#3B2314" },
  { nama: "Kertas", hex: "#FFFBF2" },
  { nama: "Hijau Olive (status baik)", hex: "#7A8B3D" },
];

export default function ReferensiPage() {
  return (
    <AppShell>
      <PageHead title="Referensi Desain" sub="Sumber inspirasi dan alasan di balik gaya KARSA SDM." />
      <div className="notice" style={{ marginBottom: 18 }}>📌 Halaman referensi — kontennya memang statis (daftar referensi desain & palet warna), BUKAN data aplikasi. Seluruh data operasional KARSA (karyawan, divisi, absensi, cuti, payroll, rekrutmen, kinerja) diambil dinamis dari API/database.</div>
      <div className="rainbow" aria-hidden><i /><i /><i /><i /></div>

      <div className="grid two" style={{ marginBottom: 18 }}>
        <div className="card">
          <h2 style={{ marginTop: 0 }}>Sumber Referensi</h2>
          {SUMBER.map((s) => (
            <div key={s.nama} style={{ borderBottom: "1.5px solid rgba(59,35,20,.18)", padding: "10px 0" }}>
              <b>{s.nama}</b> <span className="chip default">{s.platform}</span>
              <p style={{ margin: "5px 0 0", fontSize: 14 }}>{s.ket}</p>
            </div>
          ))}
          <p style={{ fontSize: 12.5, opacity: 0.8 }}>Catatan: referensi di atas adalah karya pihak ketiga di Behance/Dribbble yang dipakai sebagai inspirasi arah visual, bukan aset yang disalin ke aplikasi ini.</p>
        </div>

        <div className="card">
          <h2 style={{ marginTop: 0 }}>Palet Warna</h2>
          <div className="grid" style={{ gridTemplateColumns: "1fr 1fr" }}>
            {PALET.map((p) => (
              <div key={p.hex}>
                <div className="swatch" style={{ background: p.hex }} />
                <div style={{ fontSize: 13, marginTop: 5 }}><b>{p.nama}</b><br />{p.hex}</div>
              </div>
            ))}
          </div>
        </div>
      </div>

      <div className="card">
        <h2 style={{ marginTop: 0 }}>Mengapa Gaya Retro Space-Age 70s?</h2>
        <div style={{ display: "flex", gap: 18, flexWrap: "wrap" }}>
          <div style={{ flex: 1, minWidth: 280, fontSize: 15, lineHeight: 1.6 }}>
            <p>Aplikasi SDM umumnya tampil dingin dan generik. Gaya 70s — warna hangat oranye bakar dan mustard, serif groovy Fraunces, busur pelangi, stempel lingkaran, dan bayangan keras (hard shadow) — memberi KARSA identitas yang mudah diingat tanpa mengorbankan keterbacaan data.</p>
            <p>Elemen khas era itu memang cocok untuk data SDM: kartu statistik besar seperti papan pengumuman kantor, chip status berwarna hangat untuk absensi, dan tombol pill yang tegas untuk aksi persetujuan. Tekstur grain kertas halus di latar krem menjaga layar tetap terasa “fisik” dan tidak melelahkan saat dipakai seharian.</p>
            <p>Hasilnya: perangkat lunak modern (Next.js + API Rust) dengan jiwa visual poster festival tahun 1974 — serius pada fungsi, bersenang-senang pada rupa.</p>
          </div>
          <div style={{ textAlign: "center" }}>
            <div className="stamp" style={{ width: 120, height: 120, fontSize: 15 }}>KARSA<br />SDM<br />★ 70s ★</div>
            <div className="arc" aria-hidden style={{ width: 160, marginTop: 16 }} />
          </div>
        </div>
      </div>
    </AppShell>
  );
}
