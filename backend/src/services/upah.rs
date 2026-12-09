use crate::entities::{karyawan as karyawan_entity, upah_minimum};
use crate::models::PeringatanUmkItem;
use chrono::Datelike;

/// Logika upah minimum (UMP/UMK, migrasi 014): label wilayah,
/// resolusi baris yang berlaku untuk seorang karyawan, dan daftar
/// peringatan gaji di bawah upah minimum. CRUD master datanya ada
/// di handler + Repository (pola yang sama seperti modul lain).

/// Label wilayah tampil: "Provinsi" atau "Kab/Kota, Provinsi".
pub fn wilayah_label(provinsi: &str, kabupaten_kota: Option<&str>) -> String {
    match kabupaten_kota {
        Some(k) if !k.is_empty() => format!("{k}, {provinsi}"),
        _ => provinsi.to_string(),
    }
}

/// Resolusi upah minimum yang berlaku untuk karyawan pada tahun
/// tertentu: baris kabupaten/kota karyawan didahulukan, fallback
/// baris provinsi (kabupaten_kota NULL). Hanya baris AKTIF.
/// Mengembalikan (baris, label wilayah).
pub fn resolusi<'a>(
    baris: &'a [upah_minimum::Model],
    provinsi: &str,
    kabupaten_kota: Option<&str>,
    tahun: i32,
) -> Option<(&'a upah_minimum::Model, String)> {
    let cocok = |b: &upah_minimum::Model| b.tahun == tahun && b.aktif && b.provinsi == provinsi;
    if let Some(kab) = kabupaten_kota {
        if !kab.is_empty() {
            if let Some(b) = baris.iter().find(|b| cocok(b) && b.kabupaten_kota.as_deref() == Some(kab)) {
                return Some((b, wilayah_label(provinsi, Some(kab))));
            }
        }
    }
    baris.iter().find(|b| cocok(b) && b.kabupaten_kota.is_none())
        .map(|b| (b, provinsi.to_string()))
}

/// Daftar karyawan AKTIF yang gaji pokoknya di bawah upah minimum
/// wilayah & tahun berjalan — dipakai lencana daftar karyawan dan
/// widget dashboard. Karyawan tanpa provinsi / tanpa baris upah
/// yang cocok dilewati (tidak ada dasar perbandingan).
pub fn peringatan_dari(
    karyawan: &[karyawan_entity::Model],
    baris: &[upah_minimum::Model],
    tahun: i32,
) -> Vec<PeringatanUmkItem> {
    let mut hasil = Vec::new();
    for k in karyawan {
        if k.status != "Aktif" { continue; }
        let Some(provinsi) = k.provinsi.as_deref().filter(|s| !s.is_empty()) else { continue };
        let Some((um, label)) = resolusi(baris, provinsi, k.kabupaten_kota.as_deref(), tahun) else { continue };
        if k.gaji_pokok < um.nilai {
            hasil.push(PeringatanUmkItem {
                karyawan_id: k.id, karyawan_nama: k.nama.clone(), divisi: k.divisi.clone(),
                gaji_pokok: k.gaji_pokok, provinsi: provinsi.to_string(),
                kabupaten_kota: k.kabupaten_kota.clone(),
                upah_minimum: um.nilai, wilayah_label: label, tahun,
            });
        }
    }
    hasil
}

/// Tahun berjalan menurut jam lokal server.
pub fn tahun_berjalan() -> i32 { chrono::Local::now().year() }

#[cfg(test)]
mod tests {
    use super::*;

    fn baris(id: i32, provinsi: &str, kab: Option<&str>, tahun: i32, nilai: i64) -> upah_minimum::Model {
        upah_minimum::Model {
            id, provinsi: provinsi.into(), kabupaten_kota: kab.map(|s| s.to_string()),
            tahun, nilai, aktif: true, dibuat_pada: "2026-01-01T00:00:00".into(),
            diubah_pada: "2026-01-01T00:00:00".into(),
        }
    }

    #[test]
    fn umk_didahulukan_dari_ump() {
        let data = vec![
            baris(1, "Jambi", None, 2026, 3_471_497),
            baris(2, "Jambi", Some("Kota Jambi"), 2026, 3_868_963),
        ];
        let (b, label) = resolusi(&data, "Jambi", Some("Kota Jambi"), 2026).unwrap();
        assert_eq!(b.nilai, 3_868_963);
        assert_eq!(label, "Kota Jambi, Jambi");
        // Tanpa kabupaten/kota -> UMP provinsi.
        let (b2, _) = resolusi(&data, "Jambi", None, 2026).unwrap();
        assert_eq!(b2.nilai, 3_471_497);
        // Kabupaten tanpa baris UMK -> fallback UMP.
        let (b3, _) = resolusi(&data, "Jambi", Some("Tanjab Barat"), 2026).unwrap();
        assert_eq!(b3.nilai, 3_471_497);
        // Tahun lain tidak cocok.
        assert!(resolusi(&data, "Jambi", None, 2025).is_none());
    }
}
