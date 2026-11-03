//! Perhitungan payroll — PERHITUNGAN CONTOH (bukan aturan pajak resmi):
//! - tunjangan            = 10% x gaji_pokok
//! - bpjs_kesehatan       =  1% x gaji_pokok
//! - bpjs_ketenagakerjaan =  2% x gaji_pokok
//! - pph21                =  5% x (gaji_pokok + tunjangan), hanya bila
//!   penghasilan bruto (gaji_pokok + tunjangan) > Rp5.000.000, selain itu 0
//! - gaji_bersih = gaji_pokok + tunjangan - bpjs_kesehatan
//!                 - bpjs_ketenagakerjaan - pph21

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HasilPayroll {
    pub tunjangan: i64,
    pub bpjs_kesehatan: i64,
    pub bpjs_ketenagakerjaan: i64,
    pub pph21: i64,
    pub gaji_bersih: i64,
}

pub fn hitung_payroll(gaji_pokok: i64) -> HasilPayroll {
    let tunjangan = gaji_pokok * 10 / 100;
    let bpjs_kesehatan = gaji_pokok / 100;
    let bpjs_ketenagakerjaan = gaji_pokok * 2 / 100;
    let bruto = gaji_pokok + tunjangan;
    let pph21 = if bruto > 5_000_000 { bruto * 5 / 100 } else { 0 };
    HasilPayroll {
        tunjangan, bpjs_kesehatan, bpjs_ketenagakerjaan, pph21,
        gaji_bersih: gaji_pokok + tunjangan - bpjs_kesehatan - bpjs_ketenagakerjaan - pph21,
    }
}
