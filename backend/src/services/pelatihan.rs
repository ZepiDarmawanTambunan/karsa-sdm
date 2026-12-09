//! Service pelatihan & sertifikasi: status sertifikat dihitung
//! dari tanggal berlaku_sampai relatif ke hari ini.

/// Status sertifikat: KEDALUWARSA (lewat), MENDEKATI_KEDALUWARSA
/// (<= 60 hari lagi), AKTIF (selain itu / tanpa tanggal berlaku).
pub fn status_sertifikat(berlaku_sampai: Option<chrono::NaiveDate>, hari_ini: chrono::NaiveDate) -> &'static str {
    match berlaku_sampai {
        None => "AKTIF",
        Some(d) if d < hari_ini => "KEDALUWARSA",
        Some(d) if (d - hari_ini).num_days() <= 60 => "MENDEKATI_KEDALUWARSA",
        Some(_) => "AKTIF",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::NaiveDate;

    fn d(s: &str) -> NaiveDate { NaiveDate::parse_from_str(s, "%Y-%m-%d").unwrap() }

    #[test]
    fn status_batas_60_hari() {
        let ini = d("2026-12-09");
        assert_eq!(status_sertifikat(None, ini), "AKTIF");
        assert_eq!(status_sertifikat(Some(d("2026-12-08")), ini), "KEDALUWARSA");
        assert_eq!(status_sertifikat(Some(d("2026-12-09")), ini), "MENDEKATI_KEDALUWARSA");
        assert_eq!(status_sertifikat(Some(d("2027-02-07")), ini), "MENDEKATI_KEDALUWARSA"); // tepat 60 hari
        assert_eq!(status_sertifikat(Some(d("2027-02-08")), ini), "AKTIF"); // 61 hari
        assert_eq!(status_sertifikat(Some(d("2028-01-01")), ini), "AKTIF");
    }
}

/// Rakit respons pelatihan + nama/divisi karyawan + status
/// sertifikat terhitung.
pub fn pelatihan_response(p: &crate::entities::pelatihan::Model, k: Option<&crate::entities::karyawan::Model>, hari_ini: chrono::NaiveDate) -> crate::models::PelatihanResponse {
    let berlaku = p.berlaku_sampai.as_deref().and_then(|s| chrono::NaiveDate::parse_from_str(s, "%Y-%m-%d").ok());
    crate::models::PelatihanResponse {
        id: p.id, karyawan_id: p.karyawan_id,
        karyawan_nama: k.map(|x| x.nama.clone()).unwrap_or_default(),
        divisi: k.map(|x| x.divisi.clone()).unwrap_or_default(),
        nama_pelatihan: p.nama_pelatihan.clone(), penyelenggara: p.penyelenggara.clone(),
        tanggal_mulai: p.tanggal_mulai.clone(), tanggal_selesai: p.tanggal_selesai.clone(),
        nomor_sertifikat: p.nomor_sertifikat.clone(), berlaku_sampai: p.berlaku_sampai.clone(),
        status_sertifikat: status_sertifikat(berlaku, hari_ini).to_string(),
        keterangan: p.keterangan.clone(), dibuat_pada: p.dibuat_pada.clone(), diubah_pada: p.diubah_pada.clone(),
    }
}
