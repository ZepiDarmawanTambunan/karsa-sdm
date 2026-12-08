//! PERSETUJUAN BERJENJANG (migrasi 012, Rancangan Bab 7) — alur
//! status generik untuk cuti, lembur, dan perjalanan dinas:
//!
//!   MENUNGGU_ATASAN -> MENUNGGU_HR -> Disetujui
//!   (Ditolak / Dibatalkan dapat terjadi dari tingkat mana pun)
//!
//! - Karyawan TANPA atasan langsung mulai di MENUNGGU_HR.
//! - Tingkat 1 (atasan) boleh diproses oleh: akun yang tertaut ke
//!   karyawan atasan itu, ATAU Admin HR / Manajer.
//! - Tingkat 2 (HR) hanya Admin HR / Manajer (aturan lama).
//! - Klien mengirim AKSI ("Disetujui"/"Ditolak"/"Dibatalkan");
//!   status tersimpan dihitung di sini, bukan dipercaya dari klien.
//! - Status akhir yang sudah tersimpan tidak berubah namanya:
//!   "Disetujui"/"Ditolak" sama seperti sebelum migrasi; status
//!   "Menunggu" lama dibaca sebagai MENUNGGU_HR (migrasi 012 sudah
//!   memetakannya, ini hanya toleransi baca).
use crate::auth::AuthUser;

pub const MENUNGGU_ATASAN: &str = "MENUNGGU_ATASAN";
pub const MENUNGGU_HR: &str = "MENUNGGU_HR";
pub const DISETUJUI: &str = "Disetujui";
pub const DITOLAK: &str = "Ditolak";
pub const DIBATALKAN: &str = "Dibatalkan";

/// Status awal pengajuan baru dari keberadaan atasan karyawan.
pub fn status_awal(atasan_id: Option<i32>) -> &'static str {
    if atasan_id.is_some() { MENUNGGU_ATASAN } else { MENUNGGU_HR }
}

/// Normalisasi status lama pra-migrasi.
pub fn normal(status: &str) -> &str {
    if status == "Menunggu" { MENUNGGU_HR } else { status }
}

/// Apakah pengajuan masih menunggu keputusan di tingkat mana pun.
pub fn sedang_menunggu(status: &str) -> bool {
    matches!(normal(status), MENUNGGU_ATASAN | MENUNGGU_HR)
}

/// Label ramah untuk API & UI.
pub fn label_status(status: &str) -> String {
    match normal(status) {
        MENUNGGU_ATASAN => "Menunggu Atasan".to_string(),
        MENUNGGU_HR => "Menunggu HR".to_string(),
        s => s.to_string(),
    }
}

/// Peran yang boleh memproses tingkat HR (dan tingkat atasan sebagai
/// cadangan): Admin HR & Manajer — aturan yang sama seperti sebelum
/// persetujuan berjenjang.
pub fn peran_hr(user: &AuthUser) -> bool {
    user.peran == "Admin HR" || user.peran == "Manajer"
}

/// Bolehkah pengguna ini memproses pengajuan pada statusnya sekarang?
/// - Tingkat atasan: akun tertaut karyawan atasan, atau peran HR.
/// - Tingkat HR: peran HR saja.
/// - Pembatalan: pemilik pengajuan (akun tertaut karyawan pemilik)
///   atau peran HR — diperiksa terpisah lewat boleh_batalkan.
pub fn boleh_proses(user: &AuthUser, status: &str, atasan_karyawan_id: Option<i32>) -> bool {
    match normal(status) {
        MENUNGGU_ATASAN => {
            peran_hr(user)
                || (atasan_karyawan_id.is_some() && user.karyawan_id == atasan_karyawan_id)
        }
        MENUNGGU_HR => peran_hr(user),
        _ => false,
    }
}

/// Bolehkah pengguna ini membatalkan pengajuan yang masih menunggu:
/// pemilik pengajuan sendiri atau peran HR.
pub fn boleh_batalkan(user: &AuthUser, pemilik_karyawan_id: i32) -> bool {
    peran_hr(user) || user.karyawan_id == Some(pemilik_karyawan_id)
}

/// Hitung status tersimpan berikutnya dari status sekarang + aksi.
/// None berarti transisi tidak sah (mis. aksi pada status akhir).
pub fn status_berikut(status: &str, aksi: &str) -> Option<&'static str> {
    if !sedang_menunggu(status) { return None; }
    match aksi {
        "Disetujui" => match normal(status) {
            MENUNGGU_ATASAN => Some(MENUNGGU_HR),
            MENUNGGU_HR => Some(DISETUJUI),
            _ => None,
        },
        "Ditolak" => Some(DITOLAK),
        "Dibatalkan" => Some(DIBATALKAN),
        _ => None,
    }
}

/// Apakah transisi ini adalah PERSETUJUAN FINAL (masuk Disetujui)?
pub fn persetujuan_final(status_sebelum: &str, status_sesudah: &str) -> bool {
    status_sesudah == DISETUJUI && status_sebelum != DISETUJUI
}

#[cfg(test)]
mod tests {
    use super::*;

    fn user(peran: &str, karyawan_id: Option<i32>) -> AuthUser {
        AuthUser { id: 1, nama: "Uji".into(), email: "uji@karsa.id".into(), peran: peran.into(), karyawan_id }
    }

    #[test]
    fn alur_dua_tingkat() {
        assert_eq!(status_awal(Some(3)), MENUNGGU_ATASAN);
        assert_eq!(status_awal(None), MENUNGGU_HR);
        assert_eq!(status_berikut(MENUNGGU_ATASAN, "Disetujui"), Some(MENUNGGU_HR));
        assert_eq!(status_berikut(MENUNGGU_HR, "Disetujui"), Some(DISETUJUI));
        assert_eq!(status_berikut(MENUNGGU_ATASAN, "Ditolak"), Some(DITOLAK));
        assert_eq!(status_berikut(MENUNGGU_HR, "Dibatalkan"), Some(DIBATALKAN));
        // Status akhir tidak bisa diproses lagi.
        assert_eq!(status_berikut(DISETUJUI, "Ditolak"), None);
        assert_eq!(status_berikut(DITOLAK, "Disetujui"), None);
    }

    #[test]
    fn hak_proses_per_tingkat() {
        let atasan = user("Karyawan", Some(9));
        let hr = user("Manajer", Some(2));
        let lain = user("Karyawan", Some(5));
        assert!(boleh_proses(&atasan, MENUNGGU_ATASAN, Some(9)));
        assert!(boleh_proses(&hr, MENUNGGU_ATASAN, Some(9)));
        assert!(!boleh_proses(&lain, MENUNGGU_ATASAN, Some(9)));
        assert!(!boleh_proses(&atasan, MENUNGGU_HR, Some(9)));
        assert!(boleh_proses(&hr, MENUNGGU_HR, Some(9)));
    }

    #[test]
    fn label_dan_status_lama() {
        assert_eq!(label_status(MENUNGGU_ATASAN), "Menunggu Atasan");
        assert_eq!(label_status("Menunggu"), "Menunggu HR");
        assert_eq!(label_status(DISETUJUI), "Disetujui");
        assert!(sedang_menunggu("Menunggu"));
        assert!(!sedang_menunggu(DISETUJUI));
    }
}
