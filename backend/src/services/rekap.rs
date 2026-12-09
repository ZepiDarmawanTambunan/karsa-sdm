use crate::error::AppResult;
use crate::models::RekapPajakItem;
use crate::repositories::{KaryawanRepository, ParameterRepository, PayrollRepository};
use crate::services::parameter::konteks_payroll;
use crate::services::payroll::hitung_pph_tahunan;
use sea_orm::DatabaseConnection;

/// Rekap PPh tahunan per karyawan (gaya 1721-A1) — REKAP INTERNAL
/// dari baris payroll yang tersimpan, BUKAN formulir resmi DJP.
///
/// Per karyawan per tahun:
/// - total_bruto: jumlah bruto PAJAK (bruto_pajak) baris tahun itu
///   — basis yang sama seperti rekonsiliasi Desember.
/// - iuran_karyawan: jumlah kolom bpjs_ketenagakerjaan tersimpan
///   (JHT + JP karyawan) sepanjang tahun.
/// - biaya_jabatan: dari hitung ulang tahunan (persen parameter,
///   terplafon tahunan) atas total bruto.
/// - pph_terutang: bila tahun itu punya baris bulan_terakhir resmi
///   (rekonsiliasi Desember), dihitung ulang dengan mesin yang
///   sama seperti generate Desember — sumber "REKONSILIASI_DESEMBER";
///   bila tidak, jumlah PPh bulanan tersimpan — "JUMLAH_BULANAN".
/// - pph_dibayar: jumlah PPh yang benar-benar dipotong sepanjang
///   tahun (termasuk baris Desember bila ada).
/// - selisih = pph_dibayar - pph_terutang (positif = lebih bayar).
pub async fn rekap_tahun(db: &DatabaseConnection, tahun: i32) -> AppResult<Vec<RekapPajakItem>> {
    let payroll_repo = PayrollRepository::new(db.clone());
    let karyawan_repo = KaryawanRepository::new(db.clone());
    let param_repo = ParameterRepository::new(db.clone());
    let konteks = konteks_payroll(db, &format!("{tahun}-12-31")).await?;
    let lapisan17: Vec<(i64, Option<i64>, f64)> = param_repo.list_pasal17().await?
        .iter().map(|l| (l.batas_bawah, l.batas_atas, l.tarif_persen)).collect();

    let mut hasil = Vec::new();
    for k in karyawan_repo.list(None, None, None).await? {
        let rows = payroll_repo.list_karyawan_tahun(k.id, &tahun.to_string()).await?;
        if rows.is_empty() { continue; }
        let total_bruto: i64 = rows.iter().map(|r| r.bruto_pajak).sum();
        let pph_dibayar: i64 = rows.iter().map(|r| r.pph21).sum();
        let iuran: i64 = rows.iter().map(|r| r.bpjs_ketenagakerjaan).sum();
        let ada_desember = rows.iter().any(|r| r.bulan_terakhir);
        let (biaya_jabatan, pph_terutang, sumber) = if ada_desember {
            let ptkp = param_repo.find_ptkp(&k.status_ptkp).await?
                .map(|p| p.nilai_tahunan).unwrap_or(0);
            let t = hitung_pph_tahunan(total_bruto, iuran, ptkp, &konteks, &lapisan17);
            (t.biaya_jabatan, t.pph_tahun, "REKONSILIASI_DESEMBER")
        } else {
            let bj = (total_bruto as f64 * konteks.biaya_jabatan_persen / 100.0).round() as i64;
            (bj.min(konteks.biaya_jabatan_plafon_tahunan), pph_dibayar, "JUMLAH_BULANAN")
        };
        hasil.push(RekapPajakItem {
            karyawan_id: k.id, karyawan_nama: k.nama.clone(),
            status_ptkp: Some(k.status_ptkp.clone()),
            jumlah_bulan: rows.len() as i64, total_bruto,
            biaya_jabatan, iuran_karyawan: iuran,
            total_pengurang: biaya_jabatan + iuran,
            pph_terutang, pph_dibayar, selisih: pph_dibayar - pph_terutang,
            sumber_pph: sumber.to_string(),
        });
    }
    hasil.sort_by(|a, b| a.karyawan_nama.cmp(&b.karyawan_nama));
    Ok(hasil)
}

/// Ekspor CSV rekap tahunan (label jelas: rekap internal).
pub fn rekap_csv(tahun: i32, items: &[RekapPajakItem]) -> String {
    let mut out = String::from("Rekap internal (format menyerupai 1721-A1) - BUKAN formulir resmi DJP\n");
    out.push_str(&format!("Tahun;{tahun}\n"));
    out.push_str("Nama;Status PTKP;Jumlah Bulan;Total Bruto Pajak;Biaya Jabatan;Iuran Karyawan (JHT+JP);Total Pengurang;PPh Terutang;PPh Dibayar;Selisih;Sumber PPh\n");
    for i in items {
        out.push_str(&format!(
            "{};{};{};{};{};{};{};{};{};{};{}\n",
            i.karyawan_nama.replace(';', ","),
            i.status_ptkp.clone().unwrap_or_default(),
            i.jumlah_bulan, i.total_bruto, i.biaya_jabatan, i.iuran_karyawan,
            i.total_pengurang, i.pph_terutang, i.pph_dibayar, i.selisih, i.sumber_pph,
        ));
    }
    out
}
