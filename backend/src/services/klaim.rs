use crate::entities::{kasbon, klaim};
use crate::error::AppResult;
use crate::models::{KasbonResponse, KlaimResponse};
use crate::repositories::KlaimRepository;
use crate::services::persetujuan;

/// Pembentuk respons klaim & kasbon (migrasi 016). Alur status
/// klaim memakai services::persetujuan (berjenjang generik, sama
/// seperti cuti/lembur/perjalanan). Sisa kasbon selalu dihitung
/// dari pembayaran tercatat, tidak disimpan.

pub fn klaim_response(m: &klaim::Model) -> KlaimResponse {
    KlaimResponse {
        id: m.id, karyawan_id: m.karyawan_id,
        karyawan_nama: m.nama_snapshot.clone().unwrap_or_default(),
        divisi: m.divisi_snapshot.clone().unwrap_or_default(),
        kategori_id: m.kategori_id, kategori: m.kategori_snapshot.clone(),
        tanggal: m.tanggal.clone(), nominal: m.nominal,
        keterangan: m.keterangan.clone(), status: m.status.clone(),
        status_label: persetujuan::label_status(&m.status),
        masuk_payroll: m.masuk_payroll, payroll_id: m.payroll_id,
        dibuat_pada: m.dibuat_pada.clone(),
    }
}

pub async fn kasbon_response(repo: &KlaimRepository, m: &kasbon::Model) -> AppResult<KasbonResponse> {
    let terbayar = repo.total_terbayar(m.id).await?;
    Ok(KasbonResponse {
        id: m.id, karyawan_id: m.karyawan_id,
        karyawan_nama: m.nama_snapshot.clone().unwrap_or_default(),
        divisi: m.divisi_snapshot.clone().unwrap_or_default(),
        tanggal: m.tanggal.clone(), nominal: m.nominal,
        cicilan_per_bulan: m.cicilan_per_bulan,
        total_terbayar: terbayar, sisa: (m.nominal - terbayar).max(0),
        status: m.status.clone(), keterangan: m.keterangan.clone(),
        dibuat_pada: m.dibuat_pada.clone(),
    })
}
