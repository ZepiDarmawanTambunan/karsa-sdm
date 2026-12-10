//! REKAP ABSENSI PERIODE (migrasi 024) — agregasi kehadiran per
//! karyawan dalam rentang tanggal: hadir, terlambat (+ total
//! menit & rincian tanggalnya), alpa (+ tanggalnya), izin, dinas.
//!
//! Menit terlambat satu baris = menit(jam_masuk aktual) -
//! (menit(jam mulai SNAPSHOT jadwal) + toleransi SNAPSHOT), hanya
//! untuk baris berstatus "Terlambat" yang punya jam masuk &
//! snapshot jadwal; hasil negatif diabaikan (0). Baris lama
//! sebelum migrasi 024 tidak punya snapshot toleransi
//! (jadwal_toleransi_snapshot NULL) sehingga dihitung dengan
//! toleransi 0 — didokumentasikan juga di PENJELASAN_KODE §19.
use crate::entities::absensi::Model as AbsensiModel;
use crate::models::{RekapPeriodeItem, TerlambatRincian};
use crate::services::jadwal;
use std::collections::HashMap;

/// Ringkasan master karyawan untuk rekap: nama/divisi cadangan
/// (baris absensi umumnya membawa snapshot sendiri) + status aktif.
pub struct KaryawanRingkas {
    pub nama: String,
    pub divisi: String,
    pub aktif: bool,
}

/// Menit terlambat satu baris absensi (0 bila bukan Terlambat /
/// data snapshot tidak lengkap / tidak positif).
pub fn menit_terlambat(r: &AbsensiModel) -> i64 {
    if r.status != "Terlambat" { return 0; }
    let (Some(masuk), Some(jadwal_masuk)) = (&r.jam_masuk, &r.jadwal_masuk_snapshot) else { return 0 };
    let batas = jadwal::menit(jadwal_masuk) + r.jadwal_toleransi_snapshot.unwrap_or(0);
    (jadwal::menit(masuk) - batas).max(0) as i64
}

/// Susun rekap per karyawan dari baris absensi satu periode.
/// Hanya karyawan yang ada di `master` dengan aktif = true yang
/// dimuat (karyawan Nonaktif tidak tampil di rekap Admin/Manajer;
/// untuk self-service Karyawan, pemanggil menyaring barisnya
/// sendiri lebih dulu dan memuat dirinya apa adanya).
/// Urutan: total menit terlambat terbesar dulu, lalu nama.
pub fn susun(rows: &[AbsensiModel], master: &HashMap<i32, KaryawanRingkas>, hanya_aktif: bool) -> Vec<RekapPeriodeItem> {
    let mut per: HashMap<i32, RekapPeriodeItem> = HashMap::new();
    for r in rows {
        if hanya_aktif {
            match master.get(&r.karyawan_id) {
                Some(k) if k.aktif => {}
                _ => continue,
            }
        }
        let nama = r.nama_snapshot.clone().filter(|s| !s.is_empty())
            .or_else(|| master.get(&r.karyawan_id).map(|k| k.nama.clone()))
            .unwrap_or_default();
        let divisi = r.divisi_snapshot.clone().filter(|s| !s.is_empty())
            .or_else(|| master.get(&r.karyawan_id).map(|k| k.divisi.clone()))
            .unwrap_or_default();
        let item = per.entry(r.karyawan_id).or_insert_with(|| RekapPeriodeItem {
            karyawan_id: r.karyawan_id, nama, divisi,
            jumlah_hadir: 0, jumlah_terlambat: 0, total_menit_terlambat: 0,
            terlambat_rincian: Vec::new(), jumlah_alpa: 0, tanggal_alpa: Vec::new(),
            jumlah_izin: 0, jumlah_dinas: 0, jumlah_hari_tercatat: 0,
        });
        item.jumlah_hari_tercatat += 1;
        match r.status.as_str() {
            "Hadir" => item.jumlah_hadir += 1,
            "Terlambat" => {
                item.jumlah_terlambat += 1;
                let menit = menit_terlambat(r);
                item.total_menit_terlambat += menit;
                item.terlambat_rincian.push(TerlambatRincian { tanggal: r.tanggal.clone(), menit });
            }
            "Alpa" => {
                item.jumlah_alpa += 1;
                item.tanggal_alpa.push(r.tanggal.clone());
            }
            "Izin" => item.jumlah_izin += 1,
            "Dinas" => item.jumlah_dinas += 1,
            _ => {}
        }
    }
    let mut out: Vec<RekapPeriodeItem> = per.into_values().collect();
    out.sort_by(|a, b| b.total_menit_terlambat.cmp(&a.total_menit_terlambat).then(a.nama.cmp(&b.nama)));
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::entities::absensi::Model;

    fn baris(karyawan_id: i32, tanggal: &str, status: &str, jam_masuk: Option<&str>, jadwal_masuk: Option<&str>, toleransi: Option<i32>) -> Model {
        Model {
            id: 0, karyawan_id, tanggal: tanggal.to_string(),
            jam_masuk: jam_masuk.map(|s| s.to_string()), jam_keluar: None,
            status: status.to_string(), lembur_jam: 0.0,
            nama_snapshot: Some("Uji".to_string()), divisi_snapshot: Some("Operasional".to_string()),
            jadwal_nama_snapshot: Some("Tetap".to_string()),
            jadwal_masuk_snapshot: jadwal_masuk.map(|s| s.to_string()),
            jadwal_keluar_snapshot: Some("17:00".to_string()),
            jadwal_toleransi_snapshot: toleransi,
            keterangan: None, lokasi_lat: None, lokasi_long: None,
            jarak_meter: None, penanda_lokasi: None, foto_masuk: None, foto_keluar: None,
        }
    }

    #[test]
    fn menit_terlambat_dari_snapshot() {
        // Masuk 08:15, jadwal 08:00, toleransi 0 -> 15 menit.
        assert_eq!(menit_terlambat(&baris(1, "2026-12-01", "Terlambat", Some("08:15"), Some("08:00"), Some(0))), 15);
        // Toleransi snapshot 15: masuk 08:45 -> 30 menit.
        assert_eq!(menit_terlambat(&baris(1, "2026-12-01", "Terlambat", Some("08:45"), Some("08:00"), Some(15))), 30);
        // Baris lama tanpa snapshot toleransi: toleransi 0.
        assert_eq!(menit_terlambat(&baris(1, "2026-12-01", "Terlambat", Some("08:45"), Some("08:00"), None)), 45);
        // Bukan Terlambat / tanpa jam masuk -> 0.
        assert_eq!(menit_terlambat(&baris(1, "2026-12-01", "Hadir", Some("08:45"), Some("08:00"), Some(0))), 0);
        assert_eq!(menit_terlambat(&baris(1, "2026-12-01", "Terlambat", None, Some("08:00"), Some(0))), 0);
    }

    #[test]
    fn susun_agregasi_dan_urutan() {
        let mut master = HashMap::new();
        master.insert(1, KaryawanRingkas { nama: "Uji".into(), divisi: "Operasional".into(), aktif: true });
        master.insert(2, KaryawanRingkas { nama: "Non".into(), divisi: "X".into(), aktif: false });
        let rows = vec![
            baris(1, "2026-12-01", "Terlambat", Some("08:15"), Some("08:00"), Some(0)),
            baris(1, "2026-12-02", "Terlambat", Some("08:45"), Some("08:00"), Some(0)),
            baris(1, "2026-12-03", "Alpa", None, Some("08:00"), Some(0)),
            baris(1, "2026-12-04", "Alpa", None, Some("08:00"), Some(0)),
            baris(1, "2026-12-05", "Hadir", Some("07:55"), Some("08:00"), Some(0)),
            baris(2, "2026-12-01", "Terlambat", Some("09:00"), Some("08:00"), Some(0)),
        ];
        let out = susun(&rows, &master, true);
        assert_eq!(out.len(), 1, "karyawan Nonaktif tersaring");
        let it = &out[0];
        assert_eq!(it.jumlah_terlambat, 2);
        assert_eq!(it.total_menit_terlambat, 60);
        assert_eq!(it.jumlah_alpa, 2);
        assert_eq!(it.tanggal_alpa, vec!["2026-12-03".to_string(), "2026-12-04".to_string()]);
        assert_eq!(it.jumlah_hadir, 1);
        assert_eq!(it.jumlah_hari_tercatat, 5);
    }
}
