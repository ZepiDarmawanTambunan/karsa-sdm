//! PAYROLL RESMI (migrasi 008, Rancangan Bab 4) — menggantikan
//! rumus contoh lama. Urutan hitung per karyawan per periode:
//!
//! 1. Komponen penghasilan dinominalkan dari penugasan (definisi
//!    komponen adalah DATA; nilai override per karyawan menang).
//! 2. Dasar BPJS = gaji pokok + komponen penghasilan yang ditandai
//!    masuk_dasar_bpjs (lembur TIDAK termasuk), lalu diplafon per
//!    program: Kesehatan plafon parameter, JP plafon parameter,
//!    JHT/JKK/JKM tanpa plafon.
//! 3. Iuran dihitung dari PARAMETER yang berlaku pada periode itu.
//!    Premi JKK & JKM yang dibayar perusahaan adalah PENGHASILAN
//!    kena pajak pegawai (PMK 168/2023 Pasal 5 ayat (3) — mengikuti
//!    Contoh 1 & 2 dokumen rancangan; premi Kesehatan perusahaan
//!    TIDAK ditambahkan ke bruto pajak karena kriteria angka kedua
//!    contoh dokumen tidak memasukkannya — verifikasi konsultan
//!    pajak tetap diwajibkan sebelum produksi).
//! 4. Bruto pajak = pokok + penghasilan kena pajak + premi JKK/JKM.
//!    PPh 21 bulanan = TER (kategori dari status PTKP, tabel DATA
//!    ref_tarif_ter) x bruto pajak.
//! 5. Bulan terakhir (Desember atau dipaksa): rekonsiliasi tahunan
//!    Pasal 17 — bruto setahun - biaya jabatan (terplafon) - iuran
//!    JHT/JP karyawan setahun - PTKP; PKP dibulatkan ke bawah ke
//!    ribuan; PPh bulan terakhir = PPh setahun - PPh Jan–Nov yang
//!    sudah dipotong (boleh negatif = lebih potong, dicatat apa
//!    adanya dan menambah gaji bersih bulan itu).
//!
//! Semua hasil disimpan sebagai snapshot (baris payroll + rincian
//! payroll_detail + snapshot versi parameter): slip lama TIDAK
//! pernah berubah saat parameter/master berubah.
use crate::entities::payroll::Model as PayrollModel;
use crate::error::AppResult;
use crate::repositories::{KomponenRepository, LemburRepository, PayrollRepository, ParameterRepository};
use crate::services::parameter::{konteks_payroll, KonteksPayroll};
use chrono::NaiveDate;
use sea_orm::DatabaseConnection;

/// Komponen yang sudah dinominalkan untuk satu karyawan.
#[derive(Debug, Clone)]
pub struct KomponenHitung {
    pub nama: String,
    /// PENGHASILAN atau POTONGAN.
    pub jenis: String,
    pub jumlah: i64,
    pub kena_pajak: bool,
    pub masuk_dasar_bpjs: bool,
    pub tetap: bool,
    pub keterangan: Option<String>,
}

/// Satu baris rincian slip: (nama, jenis, jumlah, keterangan).
pub type BarisDetail = (String, String, i64, Option<String>);

#[derive(Debug, Clone)]
pub struct HasilPayroll {
    pub total_penghasilan: i64,
    pub dasar_bpjs: i64,
    pub kes_perusahaan: i64,
    pub kes_karyawan: i64,
    pub jht_perusahaan: i64,
    pub jht_karyawan: i64,
    pub jkk: i64,
    pub jkm: i64,
    pub jp_perusahaan: i64,
    pub jp_karyawan: i64,
    pub bruto_pajak: i64,
    pub pph21: i64,
    pub total_potongan: i64,
    pub gaji_bersih: i64,
    /// Total iuran yang ditanggung perusahaan (bukan termasuk gaji).
    pub beban_iuran_perusahaan: i64,
    /// Total beban perusahaan = gaji dibayarkan + iuran perusahaan.
    pub total_beban_perusahaan: i64,
    pub detail: Vec<BarisDetail>,
}

fn persen(dasar: i64, persen: f64) -> i64 {
    (dasar as f64 * persen / 100.0).round() as i64
}

/// Mesin hitung bulanan MURNI (tanpa DB) — tarif TER diberikan
/// pemanggil dari tabel data; None berarti PPh belum dihitung (0).
pub fn hitung_payroll_bulanan(
    gaji_pokok: i64,
    komponen: &[KomponenHitung],
    ikut_kes: bool,
    ikut_tk: bool,
    tarif_jkk: f64,
    konteks: &KonteksPayroll,
    tarif_ter: Option<f64>,
    keterangan_pph: Option<String>,
) -> HasilPayroll {
    let penghasilan: Vec<&KomponenHitung> = komponen.iter().filter(|k| k.jenis == "PENGHASILAN").collect();
    let total_penghasilan: i64 = penghasilan.iter().map(|k| k.jumlah).sum();
    let dasar_bpjs: i64 = gaji_pokok + penghasilan.iter().filter(|k| k.masuk_dasar_bpjs).map(|k| k.jumlah).sum::<i64>();

    let (kes_perusahaan, kes_karyawan) = if ikut_kes {
        let dasar = dasar_bpjs.min(konteks.kes_plafon);
        (persen(dasar, konteks.kes_perusahaan), persen(dasar, konteks.kes_karyawan))
    } else { (0, 0) };
    let (jht_perusahaan, jht_karyawan, jkk, jkm, jp_perusahaan, jp_karyawan) = if ikut_tk {
        (
            persen(dasar_bpjs, konteks.jht_perusahaan),
            persen(dasar_bpjs, konteks.jht_karyawan),
            persen(dasar_bpjs, tarif_jkk),
            persen(dasar_bpjs, konteks.jkm_perusahaan),
            persen(dasar_bpjs.min(konteks.jp_plafon), konteks.jp_perusahaan),
            persen(dasar_bpjs.min(konteks.jp_plafon), konteks.jp_karyawan),
        )
    } else { (0, 0, 0, 0, 0, 0) };

    let penghasilan_kena_pajak: i64 = penghasilan.iter().filter(|k| k.kena_pajak).map(|k| k.jumlah).sum();
    let bruto_pajak = gaji_pokok + penghasilan_kena_pajak + jkk + jkm;
    let pph21 = tarif_ter.map(|t| persen(bruto_pajak, t)).unwrap_or(0);

    let potongan_komponen: i64 = komponen.iter().filter(|k| k.jenis == "POTONGAN").map(|k| k.jumlah).sum();
    let total_potongan = kes_karyawan + jht_karyawan + jp_karyawan + pph21 + potongan_komponen;
    let gaji_bersih = gaji_pokok + total_penghasilan - total_potongan;
    let beban_iuran_perusahaan = kes_perusahaan + jht_perusahaan + jkk + jkm + jp_perusahaan;
    let total_beban_perusahaan = gaji_pokok + total_penghasilan + beban_iuran_perusahaan;

    let mut detail: Vec<BarisDetail> = Vec::new();
    detail.push(("Gaji Pokok".into(), "PENGHASILAN".into(), gaji_pokok, None));
    for k in &penghasilan {
        detail.push((k.nama.clone(), "PENGHASILAN".into(), k.jumlah, k.keterangan.clone()));
    }
    if ikut_kes {
        detail.push(("Iuran BPJS Kesehatan (perusahaan)".into(), "BEBAN_PERUSAHAAN".into(), kes_perusahaan,
            Some(format!("{}% x dasar Rp{}", konteks.kes_perusahaan, dasar_bpjs.min(konteks.kes_plafon)))));
    }
    if ikut_tk {
        detail.push(("Iuran JHT (perusahaan)".into(), "BEBAN_PERUSAHAAN".into(), jht_perusahaan,
            Some(format!("{}% x dasar Rp{}", konteks.jht_perusahaan, dasar_bpjs))));
        detail.push(("Premi JKK (perusahaan)".into(), "BEBAN_PERUSAHAAN".into(), jkk,
            Some(format!("{}% x dasar Rp{} — menjadi penghasilan kena pajak", tarif_jkk, dasar_bpjs))));
        detail.push(("Premi JKM (perusahaan)".into(), "BEBAN_PERUSAHAAN".into(), jkm,
            Some(format!("{}% x dasar Rp{} — menjadi penghasilan kena pajak", konteks.jkm_perusahaan, dasar_bpjs))));
        detail.push(("Iuran JP (perusahaan)".into(), "BEBAN_PERUSAHAAN".into(), jp_perusahaan,
            Some(format!("{}% x dasar Rp{}", konteks.jp_perusahaan, dasar_bpjs.min(konteks.jp_plafon)))));
    }
    if ikut_kes {
        detail.push(("Iuran BPJS Kesehatan (karyawan)".into(), "POTONGAN".into(), kes_karyawan,
            Some(format!("{}% x dasar Rp{}", konteks.kes_karyawan, dasar_bpjs.min(konteks.kes_plafon)))));
    }
    if ikut_tk {
        detail.push(("Iuran JHT (karyawan)".into(), "POTONGAN".into(), jht_karyawan,
            Some(format!("{}% x dasar Rp{}", konteks.jht_karyawan, dasar_bpjs))));
        detail.push(("Iuran JP (karyawan)".into(), "POTONGAN".into(), jp_karyawan,
            Some(format!("{}% x dasar Rp{}", konteks.jp_karyawan, dasar_bpjs.min(konteks.jp_plafon)))));
    }
    detail.push(("PPh 21".into(), "POTONGAN".into(), pph21, keterangan_pph));
    for k in komponen.iter().filter(|k| k.jenis == "POTONGAN") {
        detail.push((k.nama.clone(), "POTONGAN".into(), k.jumlah, k.keterangan.clone()));
    }

    HasilPayroll {
        total_penghasilan, dasar_bpjs,
        kes_perusahaan, kes_karyawan, jht_perusahaan, jht_karyawan,
        jkk, jkm, jp_perusahaan, jp_karyawan,
        bruto_pajak, pph21, total_potongan, gaji_bersih,
        beban_iuran_perusahaan, total_beban_perusahaan, detail,
    }
}

/// Cari tarif TER untuk bruto tertentu dari lapisan data kategori.
/// Lapisan: (batas_bawah eksklusif, batas_atas inklusif/None, tarif).
pub fn tarif_ter_untuk(lapisan: &[(i64, Option<i64>, f64)], bruto: i64) -> Option<f64> {
    for (bawah, atas, tarif) in lapisan {
        let di_atas = bruto > *bawah || *bawah == 0;
        let di_bawah = atas.map(|a| bruto <= a).unwrap_or(true);
        if di_atas && di_bawah { return Some(*tarif); }
    }
    None
}

/// Hasil rekonsiliasi tahunan Pasal 17.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HasilTahunan {
    pub biaya_jabatan: i64,
    pub neto: i64,
    pub pkp: i64,
    pub pph_tahun: i64,
}

/// Hitung PPh setahun MURNI: bruto setahun - biaya jabatan (persen
/// parameter, terplafon tahunan) - iuran JHT/JP karyawan setahun -
/// PTKP; PKP dibulatkan ke bawah ke ribuan penuh; tarif progresif
/// Pasal 17 dari lapisan data.
pub fn hitung_pph_tahunan(bruto_tahun: i64, iuran_karyawan_tahun: i64, ptkp: i64, konteks: &KonteksPayroll, lapisan_pasal17: &[(i64, Option<i64>, f64)]) -> HasilTahunan {
    let biaya_jabatan = persen(bruto_tahun, konteks.biaya_jabatan_persen).min(konteks.biaya_jabatan_plafon_tahunan);
    let neto = bruto_tahun - biaya_jabatan - iuran_karyawan_tahun;
    let pkp_mentah = (neto - ptkp).max(0);
    let pkp = pkp_mentah / 1000 * 1000;
    let mut pph: i64 = 0;
    for (bawah, atas, tarif) in lapisan_pasal17 {
        if pkp > *bawah {
            let kena = pkp.min(atas.unwrap_or(pkp)) - bawah;
            if kena > 0 { pph += persen(kena, *tarif); }
        }
    }
    HasilTahunan { biaya_jabatan, neto, pkp, pph_tahun: pph }
}

/// Tanggal akhir bulan periode "YYYY-MM" (acuan versi parameter).
fn akhir_periode(periode: &str) -> String {
    let tahun: i32 = periode[..4].parse().unwrap_or(2026);
    let bulan: u32 = periode[5..7].parse().unwrap_or(1);
    let (ty, tm) = if bulan == 12 { (tahun + 1, 1) } else { (tahun, bulan + 1) };
    let pertama_berikut = NaiveDate::from_ymd_opt(ty, tm, 1).unwrap_or_else(|| NaiveDate::from_ymd_opt(2026, 1, 1).unwrap());
    (pertama_berikut - chrono::Duration::days(1)).format("%Y-%m-%d").to_string()
}

/// Generate payroll RESMI satu periode untuk semua karyawan Aktif
/// yang belum punya baris pada periode itu (baris yang sudah ada —
/// termasuk yang Terbayar — tidak pernah dihitung ulang/diubah).
pub async fn generate_payroll(db: &DatabaseConnection, periode: &str, paksa_bulan_terakhir: bool) -> AppResult<Vec<PayrollModel>> {
    let payroll_repo = PayrollRepository::new(db.clone());
    let komponen_repo = KomponenRepository::new(db.clone());
    let lembur_repo = LemburRepository::new(db.clone());
    let param_repo = ParameterRepository::new(db.clone());
    let konteks = konteks_payroll(db, &akhir_periode(periode)).await?;
    let bulan: u32 = periode[5..7].parse().unwrap_or(0);
    let bulan_terakhir = paksa_bulan_terakhir || bulan == 12;
    let tahun = &periode[..4];

    let aktif = crate::repositories::KaryawanRepository::new(db.clone()).list_aktif().await?;
    for k in &aktif {
        // Generate ULANG menghitung ulang baris yang masih "Proses"
        // (draf): koreksi yang datang setelah generate pertama —
        // klaim/lembur yang baru disetujui, kasbon baru, perubahan
        // komponen — harus tercermin. Baris "Terbayar" adalah final
        // dan TIDAK pernah diubah generate. Sebelum hitung ulang,
        // tautan baris lama dilepas (lembur/klaim/THR kembali belum
        // masuk payroll; pembayaran kasbon baris itu dihapus) agar
        // tidak ada yang ganda atau hilang diam-diam.
        let klaim_repo_awal = crate::repositories::KlaimRepository::new(db.clone());
        let thr_repo_awal = crate::repositories::ThrRepository::new(db.clone());
        let mut hitung_ulang_id: Option<i32> = None;
        if let Some(lama) = payroll_repo.find_by_karyawan_periode(k.id, periode).await? {
            if lama.status == "Terbayar" { continue; }
            let sekarang = chrono::Local::now().format("%Y-%m-%dT%H:%M:%S").to_string();
            lembur_repo.lepaskan_payroll(lama.id).await?;
            klaim_repo_awal.lepaskan_payroll(lama.id, &sekarang).await?;
            thr_repo_awal.lepaskan_payroll(lama.id).await?;
            for kb_id in klaim_repo_awal.hapus_pembayaran_payroll(lama.id).await? {
                // Kasbon yang sempat LUNAS hanya karena pembayaran
                // baris ini kembali AKTIF bila sisanya muncul lagi.
                if let Some(kb) = klaim_repo_awal.find_kasbon(kb_id).await? {
                    let sisa = kb.nominal - klaim_repo_awal.total_terbayar(kb_id).await?;
                    if sisa > 0 && kb.status == "LUNAS" {
                        klaim_repo_awal.set_status_kasbon(kb_id, "AKTIF", &sekarang).await?;
                    }
                }
            }
            hitung_ulang_id = Some(lama.id);
        }

        // 1) Nominalkan komponen dari penugasan aktif.
        let mut komponen: Vec<KomponenHitung> = Vec::new();
        let mut bruto_dasar_non_bruto: i64 = k.gaji_pokok;
        let mut tertunda_bruto: Vec<(crate::entities::komponen_gaji::Model, Option<f64>, Option<i64>)> = Vec::new();
        for t in komponen_repo.list_penugasan(k.id).await? {
            if !t.aktif { continue; }
            let Some(def) = komponen_repo.find_by_id(t.komponen_id).await? else { continue };
            if !def.aktif { continue; }
            let persen_efektif = t.nilai_persen_override.or(def.nilai_persen);
            let nominal_efektif = t.nilai_nominal_override.or(def.nilai_nominal);
            match def.basis.as_str() {
                "NOMINAL" => {
                    let jumlah = nominal_efektif.unwrap_or(0);
                    if def.jenis == "PENGHASILAN" { bruto_dasar_non_bruto += jumlah; }
                    komponen.push(KomponenHitung {
                        nama: def.nama.clone(), jenis: def.jenis.clone(), jumlah,
                        kena_pajak: def.kena_pajak, masuk_dasar_bpjs: def.masuk_dasar_bpjs, tetap: def.tetap,
                        keterangan: Some("nominal tetap".into()),
                    });
                }
                "PERSEN_POKOK" => {
                    let p = persen_efektif.unwrap_or(0.0);
                    let jumlah = persen(k.gaji_pokok, p);
                    if def.jenis == "PENGHASILAN" { bruto_dasar_non_bruto += jumlah; }
                    komponen.push(KomponenHitung {
                        nama: def.nama.clone(), jenis: def.jenis.clone(), jumlah,
                        kena_pajak: def.kena_pajak, masuk_dasar_bpjs: def.masuk_dasar_bpjs, tetap: def.tetap,
                        keterangan: Some(format!("{}% dari gaji pokok", p)),
                    });
                }
                "PERSEN_BRUTO" => tertunda_bruto.push((def, persen_efektif, nominal_efektif)),
                "MANUAL" => {
                    if let Some(jumlah) = nominal_efektif {
                        if def.jenis == "PENGHASILAN" { bruto_dasar_non_bruto += jumlah; }
                        komponen.push(KomponenHitung {
                            nama: def.nama.clone(), jenis: def.jenis.clone(), jumlah,
                            kena_pajak: def.kena_pajak, masuk_dasar_bpjs: def.masuk_dasar_bpjs, tetap: def.tetap,
                            keterangan: Some("nilai manual per karyawan".into()),
                        });
                    }
                }
                // OTOMATIS diisi mesin lain (lembur) — definisi murni
                // tidak dinominalkan di sini.
                _ => {}
            }
        }
        for (def, persen_efektif, _) in tertunda_bruto {
            let p = persen_efektif.unwrap_or(0.0);
            let jumlah = persen(bruto_dasar_non_bruto, p);
            komponen.push(KomponenHitung {
                nama: def.nama.clone(), jenis: def.jenis.clone(), jumlah,
                kena_pajak: def.kena_pajak, masuk_dasar_bpjs: def.masuk_dasar_bpjs, tetap: def.tetap,
                keterangan: Some(format!("{}% dari bruto dasar", p)),
            });
        }

        // 2) Lembur Disetujui periode ini -> komponen OTOMATIS.
        let lembur_rows = lembur_repo.list_disetujui_belum_payroll(k.id, periode).await?;
        let total_lembur: i64 = lembur_rows.iter().map(|l| l.total_upah).sum();
        if total_lembur > 0 {
            komponen.push(KomponenHitung {
                nama: "Upah Lembur".into(), jenis: "PENGHASILAN".into(), jumlah: total_lembur,
                kena_pajak: true, masuk_dasar_bpjs: false, tetap: false,
                keterangan: Some(format!("{} pengajuan lembur disetujui", lembur_rows.len())),
            });
        }

        // 2b) Klaim Disetujui periode ini (migrasi 016) -> penghasilan
        // NON-kena-pajak (reimbursement): tidak menambah bruto pajak
        // dan tidak masuk dasar BPJS. Satu baris rincian per klaim
        // agar slip transparan; klaim ditandai masuk payroll setelah
        // baris payroll tersimpan (idempoten seperti lembur).
        let klaim_repo = crate::repositories::KlaimRepository::new(db.clone());
        let klaim_rows = klaim_repo.list_disetujui_belum_payroll(k.id, periode).await?;
        for kl in &klaim_rows {
            komponen.push(KomponenHitung {
                nama: format!("Klaim {}", kl.kategori_snapshot), jenis: "PENGHASILAN".into(),
                jumlah: kl.nominal, kena_pajak: false, masuk_dasar_bpjs: false, tetap: false,
                keterangan: Some(format!("Reimbursement klaim #{} tanggal {} (non-kena pajak)", kl.id, kl.tanggal)),
            });
        }

        // 2c) Kasbon AKTIF (migrasi 016) -> potongan non-pajak
        // sebesar min(cicilan, sisa). Pembayaran dicatat setelah
        // baris payroll tersimpan (satu baris per kasbon per
        // payroll, UNIQUE). Generate ulang aman: pembayaran milik
        // baris lama sudah dihapus di awal loop, jadi potongan
        // dihitung dari sisa terkini dan tidak pernah ganda.
        let mut potongan_kasbon: Vec<(i32, i64, i64)> = Vec::new(); // (kasbon_id, potongan, sisa_sesudah)
        for kb in klaim_repo.list_kasbon_aktif_karyawan(k.id).await? {
            let terbayar = klaim_repo.total_terbayar(kb.id).await?;
            let sisa = kb.nominal - terbayar;
            if sisa <= 0 { continue; }
            let potong = kb.cicilan_per_bulan.min(sisa);
            if potong <= 0 { continue; }
            komponen.push(KomponenHitung {
                nama: "Potongan Kasbon".into(), jenis: "POTONGAN".into(), jumlah: potong,
                kena_pajak: false, masuk_dasar_bpjs: false, tetap: false,
                keterangan: Some(format!("Cicilan kasbon #{} — sisa setelah potongan Rp{}", kb.id, sisa - potong)),
            });
            potongan_kasbon.push((kb.id, potong, sisa - potong));
        }

        // 2d) THR TERBAYAR yang tanggal bayarnya jatuh pada periode
        // ini (migrasi 019) -> penghasilan KENA PAJAK: digabung ke
        // bruto bulan pembayaran (tarif TER bulan itu berlaku atas
        // total bruto termasuk THR). Perlakuan ini mengikuti
        // praktik TER atas penghasilan tidak teratur; tetap perlu
        // konfirmasi konsultan pajak (lihat README). Penerima
        // ditandai payroll_id setelah baris tersimpan.
        let thr_repo = crate::repositories::ThrRepository::new(db.clone());
        let thr_rows = thr_repo.penerima_untuk_periode(k.id, periode).await?;
        for (jadwal, penerima) in &thr_rows {
            komponen.push(KomponenHitung {
                nama: format!("THR {}", jadwal.tahun), jenis: "PENGHASILAN".into(),
                jumlah: penerima.nominal, kena_pajak: true, masuk_dasar_bpjs: false, tetap: false,
                keterangan: Some(format!("THR {} dibayar {} — masa kerja {} bulan, upah sebulan Rp{} (kena pajak)", jadwal.tahun, jadwal.tanggal_bayar, penerima.masa_kerja_bulan, penerima.upah_sebulan)),
            });
        }

        // 3) Hitung dua fase: bruto dulu (untuk mencari tarif TER
        // dari tabel data), lalu hasil final dengan tarif itu.
        let kelas_jkk = k.kelas_risiko_jkk.unwrap_or(konteks.jkk_kelas_perusahaan);
        let tarif_jkk = konteks.tarif_jkk(kelas_jkk);
        let awal = hitung_payroll_bulanan(k.gaji_pokok, &komponen, k.ikut_bpjs_kes, k.ikut_bpjs_tk, tarif_jkk, &konteks, None, None);
        let ptkp_row = param_repo.find_ptkp(&k.status_ptkp).await?;
        let (kategori_ter, tarif_ter) = match &ptkp_row {
            Some(p) => {
                let lapisan: Vec<(i64, Option<i64>, f64)> = param_repo.list_ter(&p.kategori_ter).await?
                    .iter().map(|l| (l.batas_bawah, l.batas_atas, l.tarif_persen)).collect();
                (Some(p.kategori_ter.clone()), tarif_ter_untuk(&lapisan, awal.bruto_pajak))
            }
            None => (None, None),
        };
        let keterangan_pph = match (kategori_ter.as_deref(), tarif_ter) {
            (Some(kat), Some(t)) => Some(format!("TER {} {}% x bruto pajak", kat, t)),
            _ => Some("TER 0%".into()),
        };
        let mut hasil = hitung_payroll_bulanan(k.gaji_pokok, &komponen, k.ikut_bpjs_kes, k.ikut_bpjs_tk, tarif_jkk, &konteks, tarif_ter, keterangan_pph);

        // 4) Bulan terakhir: rekonsiliasi tahunan Pasal 17.
        if bulan_terakhir {
            if let Some(p) = &ptkp_row {
                let lapisan17: Vec<(i64, Option<i64>, f64)> = param_repo.list_pasal17().await?
                    .iter().map(|l| (l.batas_bawah, l.batas_atas, l.tarif_persen)).collect();
                // Kecualikan baris periode ini sendiri: pada hitung
                // ulang, baris lama periode yang sama masih tersimpan
                // dan tidak boleh ikut terhitung (akan ganda).
                let baris_tahun: Vec<_> = payroll_repo.list_karyawan_tahun(k.id, tahun).await?
                    .into_iter().filter(|b| b.periode != periode).collect();
                let bruto_tahun: i64 = baris_tahun.iter().map(|b| b.bruto_pajak).sum::<i64>() + hasil.bruto_pajak;
                let iuran_tahun: i64 = baris_tahun.iter().map(|b| b.bpjs_ketenagakerjaan).sum::<i64>()
                    + hasil.jht_karyawan + hasil.jp_karyawan;
                let pph_terbayar: i64 = baris_tahun.iter().map(|b| b.pph21).sum();
                let tahunan = hitung_pph_tahunan(bruto_tahun, iuran_tahun, p.nilai_tahunan, &konteks, &lapisan17);
                let pph_bulan_terakhir = tahunan.pph_tahun - pph_terbayar;
                // Sesuaikan hasil bulanan dengan PPh rekonsiliasi.
                hasil.gaji_bersih += hasil.pph21 - pph_bulan_terakhir;
                hasil.total_potongan += pph_bulan_terakhir - hasil.pph21;
                hasil.pph21 = pph_bulan_terakhir;
                for baris in hasil.detail.iter_mut() {
                    if baris.0 == "PPh 21" {
                        baris.2 = pph_bulan_terakhir;
                        baris.3 = Some(format!(
                            "Rekonsiliasi tahunan Pasal 17: PPh setahun Rp{} - sudah dipotong Rp{} (PKP Rp{})",
                            tahunan.pph_tahun, pph_terbayar, tahunan.pkp));
                    }
                }
            }
        }

        // 5) Simpan snapshot + tandai lembur masuk payroll.
        let baris = crate::repositories::payroll::PayrollBaru {
            karyawan_id: k.id, periode: periode.to_string(),
            gaji_pokok: k.gaji_pokok, tunjangan: hasil.total_penghasilan,
            bpjs_kesehatan: hasil.kes_karyawan,
            bpjs_ketenagakerjaan: hasil.jht_karyawan + hasil.jp_karyawan,
            pph21: hasil.pph21, gaji_bersih: hasil.gaji_bersih,
            bruto_pajak: hasil.bruto_pajak, total_beban_perusahaan: hasil.total_beban_perusahaan,
            status_ptkp_snapshot: k.status_ptkp.clone(),
            kategori_ter_snapshot: kategori_ter, tarif_ter_snapshot: tarif_ter,
            bulan_terakhir, versi_parameter_snapshot: konteks.snapshot_json.clone(),
            nama_snapshot: k.nama.clone(), divisi_snapshot: k.divisi.clone(), jabatan_snapshot: k.jabatan.clone(),
        };
        let dibuat = match hitung_ulang_id {
            Some(id) => payroll_repo.update_resmi(id, &baris, &hasil.detail).await?
                .ok_or_else(|| crate::error::AppError::not_found("baris payroll untuk dihitung ulang tidak ditemukan"))?,
            None => payroll_repo.create_resmi(&baris, &hasil.detail).await?,
        };
        for l in &lembur_rows {
            lembur_repo.tandai_masuk_payroll(l.id, dibuat.id).await?;
        }
        // Tandai klaim masuk payroll + catat pembayaran kasbon
        // (migrasi 016) pada baris payroll yang baru tersimpan.
        let sekarang = chrono::Local::now().format("%Y-%m-%dT%H:%M:%S").to_string();
        for kl in &klaim_rows {
            klaim_repo.tandai_masuk_payroll(kl.id, dibuat.id, &sekarang).await?;
        }
        for (kasbon_id, potong, sisa_sesudah) in &potongan_kasbon {
            klaim_repo.catat_pembayaran(*kasbon_id, dibuat.id, *potong, &sekarang).await?;
            if *sisa_sesudah <= 0 {
                klaim_repo.set_status_kasbon(*kasbon_id, "LUNAS", &sekarang).await?;
            }
        }
        for (_, penerima) in &thr_rows {
            thr_repo.tandai_payroll(penerima.id, dibuat.id).await?;
        }
    }
    Ok(payroll_repo.list(Some(periode)).await?)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn konteks_contoh() -> KonteksPayroll {
        KonteksPayroll {
            kes_perusahaan: 4.0, kes_karyawan: 1.0, kes_plafon: 12_000_000,
            jht_perusahaan: 3.7, jht_karyawan: 2.0,
            jkk_tarif_kelas: [0.24, 0.54, 0.89, 1.27, 1.74], jkk_kelas_perusahaan: 2,
            jkm_perusahaan: 0.3, jp_perusahaan: 2.0, jp_karyawan: 1.0, jp_plafon: 11_086_300,
            biaya_jabatan_persen: 5.0, biaya_jabatan_plafon_bulanan: 500_000,
            biaya_jabatan_plafon_tahunan: 6_000_000, snapshot_json: "{}".into(),
        }
    }

    #[test]
    fn contoh_1_dokumen_tk0_pokok_8jt() {
        // Kriteria WAJIB dokumen Contoh 1: TK/0, pokok 8jt, JKK kelas II.
        let k = konteks_contoh();
        let h = hitung_payroll_bulanan(8_000_000, &[], true, true, 0.54, &k, Some(1.5), None);
        assert_eq!(h.jkk, 43_200);
        assert_eq!(h.jkm, 24_000);
        assert_eq!(h.bruto_pajak, 8_067_200);
        assert_eq!(h.pph21, 121_008);
        assert_eq!(h.kes_karyawan, 80_000);
        assert_eq!(h.jht_karyawan, 160_000);
        assert_eq!(h.jp_karyawan, 80_000);
        assert_eq!(h.gaji_bersih, 7_558_992);
        assert_eq!(h.beban_iuran_perusahaan, 843_200);
    }

    #[test]
    fn contoh_2_dokumen_k1_tunjangan_jabatan_plafon_jp_baru() {
        // Kriteria WAJIB Contoh 2 (plafon JP BARU 11.086.300):
        // K/1, pokok 15jt + Tunjangan Jabatan 10% PERSEN_POKOK.
        let k = konteks_contoh();
        let komponen = vec![KomponenHitung {
            nama: "Tunjangan Jabatan".into(), jenis: "PENGHASILAN".into(), jumlah: 1_500_000,
            kena_pajak: true, masuk_dasar_bpjs: true, tetap: true, keterangan: None,
        }];
        let h = hitung_payroll_bulanan(15_000_000, &komponen, true, true, 0.54, &k, Some(7.0), None);
        assert_eq!(h.dasar_bpjs, 16_500_000);
        assert_eq!(h.jkk, 89_100);
        assert_eq!(h.jkm, 49_500);
        assert_eq!(h.bruto_pajak, 16_638_600);
        assert_eq!(h.pph21, 1_164_702);
        assert_eq!(h.kes_karyawan, 120_000); // dasar terplafon 12jt
        assert_eq!(h.jht_karyawan, 330_000);
        assert_eq!(h.jp_karyawan, 110_863); // 1% x 11.086.300
        assert_eq!(h.gaji_bersih, 14_774_435);
    }

    #[test]
    fn desember_contoh_1_rekonsiliasi_423212() {
        // Ilustrasi Desember dokumen Contoh 1: bruto setahun
        // 96.806.400; biaya jabatan 4.840.320; pengurang JHT+JP
        // 2.880.000; PKP 35.086.000; PPh setahun 1.754.300;
        // Jan–Nov terbayar 1.331.088 -> Desember 423.212.
        let k = konteks_contoh();
        let lapisan = vec![
            (0, Some(60_000_000), 5.0),
            (60_000_000, Some(250_000_000), 15.0),
            (250_000_000, Some(500_000_000), 25.0),
            (500_000_000, Some(5_000_000_000), 30.0),
            (5_000_000_000, None, 35.0),
        ];
        let t = hitung_pph_tahunan(96_806_400, 2_880_000, 54_000_000, &k, &lapisan);
        assert_eq!(t.biaya_jabatan, 4_840_320);
        assert_eq!(t.neto, 89_086_080);
        assert_eq!(t.pkp, 35_086_000);
        assert_eq!(t.pph_tahun, 1_754_300);
        assert_eq!(t.pph_tahun - 1_331_088, 423_212);
    }

    #[test]
    fn tarif_ter_memilih_lapisan_benar() {
        let lapisan = vec![
            (0, Some(5_400_000), 0.0),
            (5_400_000, Some(5_650_000), 0.25),
            (7_500_000, Some(8_550_000), 1.5),
            (8_550_000, Some(9_650_000), 1.75),
        ];
        assert_eq!(tarif_ter_untuk(&lapisan, 5_400_000), Some(0.0));
        assert_eq!(tarif_ter_untuk(&lapisan, 5_400_001), Some(0.25));
        assert_eq!(tarif_ter_untuk(&lapisan, 8_067_200), Some(1.5));
        assert_eq!(tarif_ter_untuk(&lapisan, 9_650_000), Some(1.75));
    }

    #[test]
    fn tanpa_bpjs_semua_iuran_nol() {
        let k = konteks_contoh();
        let h = hitung_payroll_bulanan(8_000_000, &[], false, false, 0.54, &k, Some(1.5), None);
        assert_eq!(h.kes_karyawan + h.jht_karyawan + h.jp_karyawan, 0);
        assert_eq!(h.bruto_pajak, 8_000_000);
        assert_eq!(h.pph21, 120_000);
        assert_eq!(h.gaji_bersih, 8_000_000 - 120_000);
    }
}
