//! Seed idempotent: hanya berjalan bila tabel users kosong.
//! Semua penulisan lewat Repository (SeaORM), seperti jalur aplikasi.
use crate::auth::hash_password;
use crate::models::{JamKerjaInput, KaryawanInput};
use crate::repositories::*;
use crate::services::jadwal;
use chrono::{Duration, Local};
use sea_orm::DatabaseConnection;

fn kin(nama: &str, email: &str, tel: &str, divisi: &str, jabatan: &str, status: &str, masuk: &str, gaji: i64) -> KaryawanInput {
    KaryawanInput {
        nama: nama.into(), email: email.into(), telepon: Some(tel.into()), divisi: divisi.into(),
        jabatan: jabatan.into(), status: Some(status.into()), tanggal_masuk: masuk.into(), gaji_pokok: gaji,
        // Kolom payroll resmi & atasan diisi seed_referensi (langkah
        // terpisah) agar contohnya juga berlaku untuk DB ter-upgrade.
        status_ptkp: None, npwp: None, kelas_risiko_jkk: None,
        ikut_bpjs_kes: None, ikut_bpjs_tk: None, nama_bank: None,
        rekening_bank: None, atasan_id: None,
        jenis_kelamin: None, provinsi: None, kabupaten_kota: None, cabang_id: None,
    }
}

pub async fn seed_if_empty(db: DatabaseConnection) -> Result<(), sea_orm::DbErr> {
    let users = UserRepository::new(db.clone());
    if users.count().await? > 0 { return Ok(()); }

    let karyawan = KaryawanRepository::new(db.clone());
    let data = vec![
        kin("Rani Kusuma", "rani.kusuma@karsa.id", "081234567001", "Operasional", "Manajer SDM", "Aktif", "2019-03-04", 8_500_000),
        kin("Budi Santoso", "budi.santoso@karsa.id", "081234567002", "Operasional", "Manajer Operasional", "Aktif", "2018-07-16", 12_000_000),
        kin("Dewi Lestari", "dewi.lestari@karsa.id", "081234567003", "Teknologi", "Software Engineer", "Aktif", "2021-01-11", 9_500_000),
        kin("Andi Pratama", "andi.pratama@karsa.id", "081234567004", "Produksi", "Supervisor Produksi", "Aktif", "2020-05-04", 7_500_000),
        kin("Siti Rahmawati", "siti.rahmawati@karsa.id", "081234567005", "Keuangan", "Staff Keuangan", "Aktif", "2022-02-14", 6_500_000),
        kin("Joko Prasetyo", "joko.prasetyo@karsa.id", "081234567006", "Produksi", "Operator Produksi", "Aktif", "2023-06-05", 4_800_000),
        kin("Fitri Handayani", "fitri.handayani@karsa.id", "081234567007", "Pemasaran", "Marketing Executive", "Aktif", "2021-09-20", 7_000_000),
        kin("Rizky Firmansyah", "rizky.firmansyah@karsa.id", "081234567008", "Teknologi", "Backend Developer", "Aktif", "2020-11-02", 11_000_000),
        kin("Maya Putri", "maya.putri@karsa.id", "081234567009", "Pemasaran", "Content Specialist", "Cuti", "2022-08-15", 6_000_000),
        kin("Dedi Supriadi", "dedi.supriadi@karsa.id", "081234567010", "Produksi", "Teknisi Mesin", "Aktif", "2019-12-09", 5_500_000),
        kin("Nur Hidayah", "nur.hidayah@karsa.id", "081234567011", "Keuangan", "Akuntan", "Aktif", "2021-04-19", 8_000_000),
        kin("Eko Purnomo", "eko.purnomo@karsa.id", "081234567012", "Operasional", "Staff Logistik", "Aktif", "2023-01-30", 5_200_000),
        kin("Ratna Sari", "ratna.sari@karsa.id", "081234567013", "Teknologi", "QA Engineer", "Aktif", "2022-05-23", 8_500_000),
        kin("Bambang Sutrisno", "bambang.sutrisno@karsa.id", "081234567014", "Produksi", "Kepala Produksi", "Aktif", "2017-10-02", 13_000_000),
        kin("Lisa Anggraini", "lisa.anggraini@karsa.id", "081234567015", "Pemasaran", "Sales Manager", "Aktif", "2020-02-10", 12_500_000),
        kin("Agus Salim", "agus.salim@karsa.id", "081234567016", "Teknologi", "DevOps Engineer", "Nonaktif", "2019-06-17", 15_000_000),
    ];
    let mut ids: Vec<i32> = Vec::new();
    for k in &data { ids.push(karyawan.create(k).await?.id); }

    // Akun login seed; akun karyawan dikaitkan ke karyawan "Dewi Lestari" (id ke-3).
    users.create("Rani Kusuma", "admin@karsa.id", &hash_password("admin123"), "Admin HR", Some(ids[0])).await?;
    users.create("Budi Santoso", "manajer@karsa.id", &hash_password("manajer123"), "Manajer", Some(ids[1])).await?;
    users.create("Dewi Lestari", "karyawan@karsa.id", &hash_password("karyawan123"), "Karyawan", Some(ids[2])).await?;

    // Absensi: hari ini + 6 hari terakhir untuk karyawan Aktif/Cuti.
    let absensi = AbsensiRepository::new(db.clone());
    let today = Local::now().date_naive();
    for offset in (0..7).rev() {
        let d = today - Duration::days(offset);
        let ds = d.format("%Y-%m-%d").to_string();
        for (idx, k) in data.iter().enumerate() {
            if k.status.as_deref() == Some("Nonaktif") { continue; }
            let kid = ids[idx];
            if k.status.as_deref() == Some("Cuti") {
                absensi.create_berjadwal_tol(kid, &ds, None, None, "Izin", 0.0, &k.nama, &k.divisi, Some((jadwal::NAMA_TETAP_BAWAAN, "08:00", "17:00")), Some(0), None).await?;
                continue;
            }
            let pola = (idx as i64 + offset) % 10;
            let (status, masuk, lembur) = match pola {
                0 => ("Terlambat", Some("08:27".to_string()), 0.0),
                1 => ("Izin", None, 0.0),
                2 => ("Alpa", None, 0.0),
                3 => ("Hadir", Some("07:55".to_string()), 2.0),
                _ => ("Hadir", Some("07:58".to_string()), 0.0),
            };
            let keluar = if masuk.is_some() { Some("17:00".to_string()) } else { None };
            // Absensi historis seed mengikuti pola TETAP bawaan 08:00-17:00;
            // snapshot jadwalnya ditulis persis seperti check-in nyata.
            absensi.create_berjadwal_tol(kid, &ds, masuk, keluar, status, lembur, &k.nama, &k.divisi, Some((jadwal::NAMA_TETAP_BAWAAN, "08:00", "17:00")), Some(0), None).await?;
        }
    }

    // Cuti: campuran Menunggu / Disetujui / Ditolak.
    let cuti = CutiRepository::new(db.clone());
    let mulai = today.format("%Y-%m-%d").to_string();
    let selesai = (today + Duration::days(2)).format("%Y-%m-%d").to_string();
    // Status awal "MENUNGGU_HR": langkah data seed_referensi akan
    // memetakan jenis ke master, mengonsumsi saldo baris Disetujui,
    // dan menyesuaikan status menunggu ke MENUNGGU_ATASAN untuk
    // karyawan yang punya atasan (satu kali, berpenanda).
    cuti.create(ids[8], "Cuti Tahunan", &mulai, &selesai, "Liburan keluarga", &data[8].nama, &data[8].divisi, "MENUNGGU_HR", None, None).await?; // Maya — akan disetujui di bawah
    cuti.create(ids[4], "Cuti Tahunan", &mulai, &selesai, "Mudik ke kampung halaman", &data[4].nama, &data[4].divisi, "MENUNGGU_HR", None, None).await?; // Siti — Menunggu
    cuti.create(ids[6], "Izin Sakit", &mulai, &mulai, "Demam, istirahat di rumah", &data[6].nama, &data[6].divisi, "MENUNGGU_HR", None, None).await?; // Fitri — Menunggu
    cuti.create(ids[3], "Cuti Tahunan", &mulai, &selesai, "Acara keluarga", &data[3].nama, &data[3].divisi, "MENUNGGU_HR", None, None).await?; // Andi — Disetujui
    cuti.create(ids[7], "Cuti Pribadi", &mulai, &mulai, "Urusan pribadi", &data[7].nama, &data[7].divisi, "MENUNGGU_HR", None, None).await?; // Rizky — Ditolak
    let all = cuti.list(None).await?;
    if let Some(c) = all.get(0) { cuti.update_status(c.id, "Disetujui").await?; }
    if let Some(c) = all.get(3) { cuti.update_status(c.id, "Disetujui").await?; }
    if let Some(c) = all.get(4) { cuti.update_status(c.id, "Ditolak").await?; }

    // Lowongan: 4 aktif + 1 ditutup.
    let lowongan = LowonganRepository::new(db.clone());
    let kandidat = KandidatRepository::new(db.clone());
    let low_data = [
        ("Frontend Developer", "Teknologi", "Jakarta", "Aktif"),
        ("Staff Produksi", "Produksi", "Jambi", "Aktif"),
        ("Digital Marketing", "Pemasaran", "Jakarta", "Aktif"),
        ("Staff Keuangan", "Keuangan", "Jambi", "Aktif"),
        ("Kurir Logistik", "Operasional", "Jambi", "Ditutup"),
    ];
    let mut low_ids = Vec::new();
    for (posisi, divisi, tempat, status) in low_data {
        let i = crate::models::LowonganInput { posisi: posisi.into(), divisi: divisi.into(), penempatan: Some(tempat.into()), status: Some(status.into()) };
        low_ids.push(lowongan.create(&i).await?.id);
    }
    let today_s = today.format("%Y-%m-%d").to_string();
    // Kandidat tersebar di semua tahap; dua wawancara hari ini.
    kandidat.create_full("Fajar Ramadhan", "fajar.ramadhan@mail.id", "081300000001", low_ids[0], "Melamar", None, low_data[0].0).await?;
    kandidat.create_full("Intan Permata", "intan.permata@mail.id", "081300000002", low_ids[0], "Screening", None, low_data[0].0).await?;
    kandidat.create_full("Rudi Hartono", "rudi.hartono@mail.id", "081300000003", low_ids[0], "Wawancara", Some(format!("{today_s} 10:00")), low_data[0].0).await?;
    kandidat.create_full("Wulan Dari", "wulan.dari@mail.id", "081300000004", low_ids[1], "Wawancara", Some(format!("{today_s} 13:30")), low_data[1].0).await?;
    kandidat.create_full("Hendra Wijaya", "hendra.wijaya@mail.id", "081300000005", low_ids[1], "Offering", None, low_data[1].0).await?;
    kandidat.create_full("Putri Ayu", "putri.ayu@mail.id", "081300000006", low_ids[2], "Diterima", None, low_data[2].0).await?;
    kandidat.create_full("Yoga Pratama", "yoga.pratama@mail.id", "081300000007", low_ids[2], "Ditolak", None, low_data[2].0).await?;
    kandidat.create_full("Sari Melati", "sari.melati@mail.id", "081300000008", low_ids[3], "Melamar", None, low_data[3].0).await?;
    kandidat.create_full("Bima Aditya", "bima.aditya@mail.id", "081300000009", low_ids[3], "Screening", None, low_data[3].0).await?;

    // Kinerja periode berjalan untuk karyawan aktif.
    let kinerja = KinerjaRepository::new(db.clone());
    let periode = today.format("%Y-%m").to_string();
    for (idx, k) in data.iter().enumerate() {
        if k.status.as_deref() == Some("Nonaktif") { continue; }
        let skor = 72 + ((idx * 7) % 24) as i32;
        let i = crate::models::KinerjaInput { karyawan_id: ids[idx], periode: periode.clone(), skor, catatan: Some("Kinerja periode berjalan".into()) };
        kinerja.create(&i, &k.nama, &k.divisi, &k.jabatan).await?;
    }

    // Onboarding 3 orang.
    let onboarding = OnboardingRepository::new(db.clone());
    onboarding.create("Fajar Ramadhan", 40, "Lengkapi dokumen & tanda tangan kontrak").await?;
    onboarding.create("Sari Melati", 65, "Pelatihan produk dan SOP divisi").await?;
    onboarding.create("Bima Aditya", 85, "Pendampingan buddy minggu pertama").await?;

    Ok(())
}

fn jk(nama: &str, tipe: &str, masuk: &str, keluar: &str, lintas: bool, tol: i32, hari: Option<&str>) -> JamKerjaInput {
    JamKerjaInput {
        nama: nama.into(), tipe: tipe.into(), jam_masuk: masuk.into(), jam_keluar: keluar.into(),
        lintas_hari: Some(lintas), toleransi_menit: Some(tol), hari_kerja: hari.map(|s| s.to_string()),
    }
}

/// Seed JAM KERJA (migrasi 004) — berjalan TERPISAH dari seed utama
/// dan idempotent berdasarkan isi tabelnya sendiri, supaya database
/// lama yang ter-upgrade (sudah berisi user) tetap mendapat pola
/// bawaan. Isi: pola TETAP perusahaan (Senin-Jumat 08:00-17:00,
/// toleransi 0 — sama seperti perilaku lama) + 3 shift contoh
/// (Pagi/Siang/Malam, Malam lintas hari) + roster contoh hari ini
/// untuk tiga karyawan seed agar roster langsung terlihat bekerja.
pub async fn seed_jam_kerja(db: DatabaseConnection) -> Result<(), sea_orm::DbErr> {
    let pola = JamKerjaRepository::new(db.clone());
    if pola.count().await? == 0 {
        pola.create(&jk(jadwal::NAMA_TETAP_BAWAAN, "TETAP", "08:00", "17:00", false, 0, Some("1,2,3,4,5"))).await?;
        pola.create(&jk("Shift Pagi", "SHIFT", "07:00", "15:00", false, 0, None)).await?;
        pola.create(&jk("Shift Siang", "SHIFT", "15:00", "23:00", false, 0, None)).await?;
        pola.create(&jk("Shift Malam", "SHIFT", "23:00", "07:00", true, 0, None)).await?;
    }
    let roster = RosterRepository::new(db.clone());
    if roster.count().await? == 0 {
        let karyawan = KaryawanRepository::new(db.clone());
        let today = Local::now().date_naive();
        let hari_ini = today.format("%Y-%m-%d").to_string();
        let besok = (today + Duration::days(1)).format("%Y-%m-%d").to_string();
        // (email karyawan seed, nama shift, tanggal)
        let contoh: [(&str, &str, &str); 4] = [
            ("joko.prasetyo@karsa.id", "Shift Pagi", &hari_ini),
            ("joko.prasetyo@karsa.id", "Shift Pagi", &besok),
            ("dedi.supriadi@karsa.id", "Shift Siang", &hari_ini),
            ("eko.purnomo@karsa.id", "Shift Malam", &hari_ini),
        ];
        for (email, nama_shift, tanggal) in contoh {
            if let (Some(k), Some(p)) = (karyawan.find_by_email(email).await?, pola.find_by_nama(nama_shift).await?) {
                roster.upsert(k.id, tanggal, p.id).await?;
            }
        }
    }
    Ok(())
}
