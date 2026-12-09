//! Service dashboard: merakit respons dari Repository (semua angka
//! dihitung dari DB, bukan hardcode).
use crate::error::AppResult;
use crate::models::*;
use crate::repositories::*;
use chrono::{Datelike, Duration, Local, Weekday};
use sea_orm::DatabaseConnection;

fn nama_hari(w: Weekday) -> &'static str {
    match w {
        Weekday::Mon => "Senin", Weekday::Tue => "Selasa", Weekday::Wed => "Rabu",
        Weekday::Thu => "Kamis", Weekday::Fri => "Jumat", Weekday::Sat => "Sabtu",
        Weekday::Sun => "Minggu",
    }
}

pub async fn get_dashboard(db: DatabaseConnection) -> AppResult<DashboardResponse> {
    let dash = DashboardRepository::new(db.clone());
    let cuti_repo = CutiRepository::new(db.clone());
    let karyawan_repo = KaryawanRepository::new(db.clone());
    let kandidat_repo = KandidatRepository::new(db.clone());
    let lowongan_repo = LowonganRepository::new(db.clone());
    let onboarding_repo = OnboardingRepository::new(db.clone());

    let today = Local::now().date_naive();
    let today_s = today.format("%Y-%m-%d").to_string();

    // Total karyawan = karyawan yang BUKAN Nonaktif (Aktif + Cuti).
    // Karyawan Nonaktif tidak dihitung: ia sudah tidak bekerja aktif,
    // walau baris & riwayatnya tetap tersimpan dan bisa dilihat.
    let total_karyawan = dash.karyawan.count_selain_nonaktif().await? as i64;
    // Hadir hari ini = status Hadir + Terlambat pada tanggal hari ini.
    let hadir_hari_ini = dash.absensi.count_on(&today_s, &["Hadir", "Terlambat"]).await? as i64;
    let sedang_cuti = dash.karyawan.count_by_status("Cuti").await? as i64;
    let lowongan_aktif = dash.lowongan.count_by_status("Aktif").await? as i64;
    // Antrean persetujuan mencakup EMPAT modul berjenjang (cuti,
    // perjalanan, lembur, klaim) pada tingkat mana pun.
    let menunggu = cuti_repo.list_menunggu().await?;
    let klaim_repo = crate::repositories::KlaimRepository::new(db.clone());
    let klaim_menunggu_jumlah = klaim_repo.count_menunggu().await? as i64;
    let pengajuan_menunggu_jumlah = menunggu.len() as i64
        + crate::repositories::PerjalananRepository::new(db.clone()).count_menunggu().await? as i64
        + crate::repositories::LemburRepository::new(db.clone()).count_menunggu().await? as i64
        + klaim_menunggu_jumlah;

    // Grafik 7 hari terakhir (termasuk hari ini), urut menaik.
    let dari = today - Duration::days(6);
    let rows = dash.absensi.list_between(&dari.format("%Y-%m-%d").to_string(), &today_s).await?;
    let mut grafik = Vec::new();
    for i in 0..7 {
        let d = dari + Duration::days(i);
        let ds = d.format("%Y-%m-%d").to_string();
        let (mut h, mut t, mut iz, mut dn) = (0i64, 0i64, 0i64, 0i64);
        for r in rows.iter().filter(|r| r.tanggal == ds) {
            match r.status.as_str() { "Hadir" => h += 1, "Terlambat" => t += 1, "Izin" => iz += 1, "Dinas" => dn += 1, _ => {} }
        }
        grafik.push(GrafikItem { tanggal: ds, hari: nama_hari(d.weekday()).to_string(), hadir: h, terlambat: t, izin: iz, dinas: dn });
    }

    let mut persetujuan_menunggu = Vec::new();
    for c in &menunggu {
        let nama = karyawan_repo.find_by_id(c.karyawan_id).await?.map(|k| k.nama).unwrap_or_default();
        persetujuan_menunggu.push(CutiResponse {
            id: c.id, karyawan_id: c.karyawan_id, karyawan_nama: c.nama_snapshot.clone().filter(|n| !n.is_empty()).unwrap_or(nama),
            divisi: c.divisi_snapshot.clone().unwrap_or_default(), jenis: c.jenis.clone(),
            tanggal_mulai: c.tanggal_mulai.clone(), tanggal_selesai: c.tanggal_selesai.clone(),
            alasan: c.alasan.clone(), status: c.status.clone(),
            status_label: crate::services::persetujuan::label_status(&c.status),
            jenis_cuti_id: c.jenis_cuti_id, jumlah_hari: c.jumlah_hari,
        });
    }

    let onboarding = onboarding_repo.list().await?.into_iter()
        .map(|o| OnboardingItem { id: o.id, nama: o.nama, tahap_persen: o.tahap_persen, tugas: o.tugas }).collect();

    let mut jadwal_wawancara = Vec::new();
    for k in kandidat_repo.list(None).await? {
        if let Some(w) = &k.waktu_wawancara {
            if w.starts_with(&today_s) {
                let posisi = lowongan_repo.find_by_id(k.lowongan_id).await?.map(|l| l.posisi).unwrap_or_default();
                jadwal_wawancara.push(JadwalItem { id: k.id, kandidat_nama: k.nama.clone(), posisi, waktu: w.clone() });
            }
        }
    }

    // Widget pengingat kontrak: kontrak Berjalan berakhir <= 30
    // hari ke depan (termasuk yang sudah lewat tanggalnya).
    let kontrak_repo = crate::repositories::KontrakRepository::new(db.clone());
    let batas = (today + Duration::days(30)).format("%Y-%m-%d").to_string();
    let pembagi = crate::services::parameter::nilai_f64(&db, "pkwt.kompensasi.pembagi", &today_s).await.unwrap_or(12.0);
    let mut kontrak_segera_berakhir = Vec::new();
    for k in kontrak_repo.list_segera_berakhir(&batas).await? {
        let master = karyawan_repo.find_by_id(k.karyawan_id).await?;
        let nama = k.nama_snapshot.clone().filter(|n| !n.is_empty())
            .unwrap_or_else(|| master.as_ref().map(|m| m.nama.clone()).unwrap_or_default());
        let divisi = k.divisi_snapshot.clone().filter(|d| !d.is_empty())
            .unwrap_or_else(|| master.as_ref().map(|m| m.divisi.clone()).unwrap_or_default());
        let jabatan = k.jabatan_snapshot.clone().filter(|j| !j.is_empty())
            .unwrap_or_else(|| master.as_ref().map(|m| m.jabatan.clone()).unwrap_or_default());
        kontrak_segera_berakhir.push(crate::services::kontrak::respons(&k, nama, divisi, jabatan, &today_s, pembagi));
    }

    // Widget SP aktif (migrasi 015): SP berstatus AKTIF yang masa
    // berlakunya belum lewat hari ini.
    let karier_repo = crate::repositories::KarierRepository::new(db.clone());
    let mut sp_aktif = Vec::new();
    for sp in karier_repo.list_sp_berlaku(&today_s).await? {
        let nama = karyawan_repo.find_by_id(sp.karyawan_id).await?.map(|k| k.nama).unwrap_or_default();
        sp_aktif.push(crate::services::karier::sp_response(&sp, &nama, &today_s));
    }

    // Peringatan upah minimum (migrasi 014): karyawan Aktif dengan
    // gaji pokok di bawah UMP/UMK wilayah & tahun berjalan.
    let tahun_ini = today.year();
    let upah_repo = crate::repositories::UpahMinimumRepository::new(db.clone());
    let baris_upah = upah_repo.list(Some(tahun_ini), true).await?;
    let karyawan_di_bawah_umk = crate::services::upah::peringatan_dari(
        &karyawan_repo.list(None, None, None).await?, &baris_upah, tahun_ini,
    );

    // Hitungan per cabang (migrasi 018): karyawan selain Nonaktif
    // dikelompokkan per cabang_id; tanpa cabang dihitung terpisah.
    let semua_karyawan = karyawan_repo.list(None, None, None).await?;
    let cabang_repo = crate::repositories::CabangRepository::new(db.clone());
    let mut per_cabang: Vec<crate::models::CabangRingkasan> = Vec::new();
    for c in cabang_repo.list().await? {
        let jumlah = semua_karyawan.iter().filter(|k| k.cabang_id == Some(c.id) && k.status != "Nonaktif").count() as i64;
        per_cabang.push(crate::models::CabangRingkasan { cabang_id: Some(c.id), nama: c.nama.clone(), jumlah });
    }
    let tanpa_cabang = semua_karyawan.iter().filter(|k| k.cabang_id.is_none() && k.status != "Nonaktif").count() as i64;
    if tanpa_cabang > 0 {
        per_cabang.push(crate::models::CabangRingkasan { cabang_id: None, nama: "Belum ditentukan".to_string(), jumlah: tanpa_cabang });
    }

    // Sertifikat mendekati kedaluwarsa (migrasi 021): status
    // terhitung MENDEKATI_KEDALUWARSA (<= 60 hari) dari berlaku_sampai.
    let pelatihan_repo = crate::repositories::PelatihanRepository::new(db.clone());
    let mut sertifikat_mendekati = Vec::new();
    for p in pelatihan_repo.list_berlaku().await? {
        let berlaku = p.berlaku_sampai.as_deref().and_then(|s| chrono::NaiveDate::parse_from_str(s, "%Y-%m-%d").ok());
        if crate::services::pelatihan::status_sertifikat(berlaku, today) == "MENDEKATI_KEDALUWARSA" {
            let k = karyawan_repo.find_by_id(p.karyawan_id).await?;
            sertifikat_mendekati.push(crate::services::pelatihan::pelatihan_response(&p, k.as_ref(), today));
        }
    }

    Ok(DashboardResponse {
        total_karyawan, hadir_hari_ini, sedang_cuti, lowongan_aktif, pengajuan_menunggu_jumlah,
        grafik_kehadiran: grafik, onboarding, persetujuan_menunggu, jadwal_wawancara,
        kontrak_segera_berakhir, sp_aktif, karyawan_di_bawah_umk, klaim_menunggu_jumlah,
        per_cabang, sertifikat_mendekati,
    })
}
