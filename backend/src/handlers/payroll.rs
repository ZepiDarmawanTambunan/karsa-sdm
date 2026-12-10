//! PAYROLL RESMI (migrasi 008, Rancangan Bab 4).
//!
//! - POST /payroll/generate: mesin resmi di Service payroll
//!   (komponen data + parameter berversi + TER + rekonsiliasi
//!   Desember). Generate ULANG menghitung ulang baris yang masih
//!   "Proses" agar koreksi (klaim/lembur yang baru disetujui,
//!   kasbon, komponen) tercermin; baris yang sudah "Terbayar"
//!   adalah final dan TIDAK pernah diubah generate.
//! - Generate & ubah status payroll: hanya Admin HR. Ekspor:
//!   Admin HR / Manajer (laporan berisi data gaji semua karyawan).
//! - GET /payroll & /payroll/:id: dibaca dari snapshot tersimpan
//!   + rincian payroll_detail (dasar halaman slip gaji).
//! - Ekspor CSV: register periode, daftar PPh 21 (bahan 1721), dan
//!   daftar iuran BPJS (bahan pelaporan iuran per program).
use crate::auth::AuthUser;
use crate::error::{AppError, AppResult, ValidJson, ValidQuery};
use crate::services::validasi;
use crate::models::{GenerateInput, PayrollDetailItem, PayrollResponse, StatusInput};
use crate::repositories::{KaryawanRepository, PayrollRepository};
use crate::services::payroll::generate_payroll;
use crate::AppState;
use axum::{extract::{Path, State}, http::{header, StatusCode}, response::IntoResponse, Json};
use serde::Deserialize;

#[derive(Deserialize)]
pub struct ListQuery { pub periode: Option<String>, pub karyawan_id: Option<i32> }

fn wajib_admin(user: &AuthUser) -> AppResult<()> {
    if user.peran != "Admin HR" {
        return Err(AppError::Forbidden("hanya Admin HR yang boleh menjalankan aksi payroll ini".into()));
    }
    Ok(())
}

fn wajib_hr_manajer(user: &AuthUser) -> AppResult<()> {
    if user.peran != "Admin HR" && user.peran != "Manajer" {
        return Err(AppError::Forbidden("hanya Admin HR atau Manajer yang boleh mengunduh laporan payroll".into()));
    }
    Ok(())
}

async fn resp(st: &AppState, p: crate::entities::payroll::Model) -> PayrollResponse {
    // PENTING (snapshot, migrasi 002/008): slip payroll dibaca dari
    // nilai yang TERSIMPAN di baris payroll + rincian detailnya —
    // TIDAK dihitung ulang dan TIDAK diambil dari data master saat
    // ini. Fallback master hanya untuk baris sangat lama yang
    // snapshot-nya kosong.
    let master = KaryawanRepository::new(st.db.clone()).find_by_id(p.karyawan_id).await.ok().flatten();
    let ambil = |snap: &Option<String>, f: fn(&crate::entities::karyawan::Model) -> String| -> String {
        match snap { Some(v) if !v.is_empty() => v.clone(), _ => master.as_ref().map(f).unwrap_or_default() }
    };
    let detail = PayrollRepository::new(st.db.clone()).list_detail(p.id).await.unwrap_or_default()
        .iter().map(|d| PayrollDetailItem {
            id: d.id, nama: d.nama_snapshot.clone(), jenis: d.jenis.clone(),
            jumlah: d.jumlah, urutan: d.urutan, keterangan: d.keterangan.clone(),
        }).collect();
    PayrollResponse {
        karyawan_nama: ambil(&p.nama_snapshot, |k| k.nama.clone()),
        divisi: ambil(&p.divisi_snapshot, |k| k.divisi.clone()),
        jabatan: ambil(&p.jabatan_snapshot, |k| k.jabatan.clone()),
        id: p.id, karyawan_id: p.karyawan_id, periode: p.periode.clone(), gaji_pokok: p.gaji_pokok,
        tunjangan: p.tunjangan, bpjs_kesehatan: p.bpjs_kesehatan, bpjs_ketenagakerjaan: p.bpjs_ketenagakerjaan,
        pph21: p.pph21, gaji_bersih: p.gaji_bersih, status: p.status.clone(),
        bruto_pajak: p.bruto_pajak, total_beban_perusahaan: p.total_beban_perusahaan,
        status_ptkp: p.status_ptkp_snapshot.clone(), kategori_ter: p.kategori_ter_snapshot.clone(),
        tarif_ter: p.tarif_ter_snapshot, bulan_terakhir: p.bulan_terakhir,
        versi_parameter: p.versi_parameter_snapshot.clone(), detail,
    }
}

pub async fn list(State(st): State<AppState>, user: AuthUser, ValidQuery(q): ValidQuery<ListQuery>) -> AppResult<Json<Vec<PayrollResponse>>> {
    if let Some(p) = &q.periode { if !p.is_empty() { validasi::validasi_periode(p, "periode")?; } }
    if let Some(k) = q.karyawan_id { validasi::validasi_id(k, "karyawan_id")?; }
    // Self-service: peran Karyawan hanya melihat slip miliknya —
    // filter karyawan_id dipaksa ke karyawan tertaut akunnya.
    let filter_karyawan = if user.peran == "Karyawan" { user.karyawan_id } else { q.karyawan_id };
    let repo = PayrollRepository::new(st.db.clone());
    let mut out = Vec::new();
    for p in repo.list(q.periode.as_deref()).await? {
        if let Some(kid) = filter_karyawan { if p.karyawan_id != kid { continue; } }
        out.push(resp(&st, p).await);
    }
    Ok(Json(out))
}

/// Slip milik akun yang login (halaman "Slip Saya").
pub async fn saya(State(st): State<AppState>, user: AuthUser) -> AppResult<Json<Vec<PayrollResponse>>> {
    let kid = user.karyawan_id
        .ok_or_else(|| AppError::bad("akun Anda tidak tertaut ke data karyawan; slip tidak tersedia"))?;
    let repo = PayrollRepository::new(st.db.clone());
    let mut out = Vec::new();
    for p in repo.list(None).await? {
        if p.karyawan_id == kid { out.push(resp(&st, p).await); }
    }
    Ok(Json(out))
}

pub async fn get_one(State(st): State<AppState>, user: AuthUser, Path(raw): Path<String>) -> AppResult<Json<PayrollResponse>> {
    let id = validasi::parse_id(&raw, "id payroll")?;
    let p = PayrollRepository::new(st.db.clone()).find_by_id(id).await?
        .ok_or_else(|| AppError::not_found("payroll tidak ditemukan"))?;
    // Self-service: slip orang lain tidak dapat dibuka peran Karyawan.
    if user.peran == "Karyawan" && user.karyawan_id != Some(p.karyawan_id) {
        return Err(AppError::Forbidden("slip gaji ini bukan milik Anda".into()));
    }
    Ok(Json(resp(&st, p).await))
}

/// Generate payroll resmi untuk semua karyawan Aktif pada periode.
/// Hanya Admin HR. Generate ulang menghitung ulang baris "Proses";
/// baris "Terbayar" tidak diubah (lihat Service payroll).
pub async fn generate(State(st): State<AppState>, user: AuthUser, ValidJson(body): ValidJson<GenerateInput>) -> AppResult<Json<Vec<PayrollResponse>>> {
    wajib_admin(&user)?;
    validasi::validasi_generate_payroll(&body.periode)?;
    let rows = generate_payroll(&st.db, &body.periode, body.paksa_bulan_terakhir.unwrap_or(false)).await?;
    crate::services::audit::catat(&crate::repositories::AuditRepository::new(st.db.clone()), Some(&user),
        "GENERATE", "payroll", None,
        format!("Generate payroll periode {}: {} baris tersedia (dibuat/diperbarui; baris Terbayar tidak diubah)", body.periode, rows.len())).await;
    let mut out = Vec::new();
    for p in rows { out.push(resp(&st, p).await); }
    Ok(Json(out))
}

pub async fn update_status(State(st): State<AppState>, user: AuthUser, Path(raw): Path<String>, ValidJson(body): ValidJson<StatusInput>) -> AppResult<Json<PayrollResponse>> {
    wajib_admin(&user)?;
    let id = validasi::parse_id(&raw, "id payroll")?;
    validasi::validasi_status_payroll(&body.status)?;
    let repo = PayrollRepository::new(st.db.clone());
    let p = repo.update_status(id, &body.status).await?.ok_or_else(|| AppError::not_found("payroll tidak ditemukan"))?;
    Ok(Json(resp(&st, p).await))
}

// ---------- Ekspor CSV ----------

fn csv_escape(s: &str) -> String {
    if s.contains(',') || s.contains('"') || s.contains('\n') { format!("\"{}\"", s.replace('"', "\"\"")) } else { s.to_string() }
}

async fn baris_periode(st: &AppState, periode: &str) -> AppResult<Vec<PayrollResponse>> {
    validasi::validasi_periode(periode, "periode")?;
    let repo = PayrollRepository::new(st.db.clone());
    let mut out = Vec::new();
    for p in repo.list(Some(periode)).await? { out.push(resp(st, p).await); }
    Ok(out)
}

/// Register payroll satu periode (semua kolom utama + total beban).
pub async fn export_register(State(st): State<AppState>, user: AuthUser, ValidQuery(q): ValidQuery<ListQuery>) -> AppResult<impl IntoResponse> {
    wajib_hr_manajer(&user)?;
    let periode = q.periode.as_deref().unwrap_or("");
    let rows = baris_periode(&st, periode).await?;
    let mut csv = String::from("id,karyawan_id,karyawan_nama,divisi,jabatan,periode,gaji_pokok,total_penghasilan,bruto_pajak,bpjs_kesehatan_karyawan,bpjs_ketenagakerjaan_karyawan,pph21,gaji_bersih,total_beban_perusahaan,status_ptkp,kategori_ter,tarif_ter,status\n");
    for r in &rows {
        csv.push_str(&format!("{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{}\n",
            r.id, r.karyawan_id, csv_escape(&r.karyawan_nama), csv_escape(&r.divisi), csv_escape(&r.jabatan),
            r.periode, r.gaji_pokok, r.tunjangan, r.bruto_pajak, r.bpjs_kesehatan, r.bpjs_ketenagakerjaan,
            r.pph21, r.gaji_bersih, r.total_beban_perusahaan,
            r.status_ptkp.clone().unwrap_or_default(), r.kategori_ter.clone().unwrap_or_default(),
            r.tarif_ter.map(|t| t.to_string()).unwrap_or_default(), r.status));
    }
    Ok((StatusCode::OK, [(header::CONTENT_TYPE, "text/csv; charset=utf-8")], csv))
}

/// Daftar PPh 21 satu periode — bahan rekap formulir 1721 (bukan
/// e-Bupot resmi; lihat README).
pub async fn export_pph(State(st): State<AppState>, user: AuthUser, ValidQuery(q): ValidQuery<ListQuery>) -> AppResult<impl IntoResponse> {
    wajib_hr_manajer(&user)?;
    let periode = q.periode.as_deref().unwrap_or("");
    let rows = baris_periode(&st, periode).await?;
    let mut csv = String::from("karyawan_id,karyawan_nama,periode,status_ptkp,kategori_ter,tarif_ter,bruto_pajak,pph21\n");
    for r in &rows {
        csv.push_str(&format!("{},{},{},{},{},{},{},{}\n",
            r.karyawan_id, csv_escape(&r.karyawan_nama), r.periode,
            r.status_ptkp.clone().unwrap_or_default(), r.kategori_ter.clone().unwrap_or_default(),
            r.tarif_ter.map(|t| t.to_string()).unwrap_or_default(), r.bruto_pajak, r.pph21));
    }
    Ok((StatusCode::OK, [(header::CONTENT_TYPE, "text/csv; charset=utf-8")], csv))
}

/// Daftar iuran BPJS satu periode per program — diambil dari
/// rincian snapshot payroll_detail agar per programnya persis
/// seperti slip (bukan dihitung ulang).
pub async fn export_bpjs(State(st): State<AppState>, user: AuthUser, ValidQuery(q): ValidQuery<ListQuery>) -> AppResult<impl IntoResponse> {
    wajib_hr_manajer(&user)?;
    let periode = q.periode.as_deref().unwrap_or("");
    let rows = baris_periode(&st, periode).await?;
    let ambil = |r: &PayrollResponse, nama: &str| -> i64 {
        r.detail.iter().filter(|d| d.nama == nama).map(|d| d.jumlah).sum()
    };
    let mut csv = String::from("karyawan_id,karyawan_nama,periode,kesehatan_perusahaan,kesehatan_karyawan,jht_perusahaan,jht_karyawan,jkk_perusahaan,jkm_perusahaan,jp_perusahaan,jp_karyawan\n");
    for r in &rows {
        csv.push_str(&format!("{},{},{},{},{},{},{},{},{},{},{}\n",
            r.karyawan_id, csv_escape(&r.karyawan_nama), r.periode,
            ambil(r, "Iuran BPJS Kesehatan (perusahaan)"), ambil(r, "Iuran BPJS Kesehatan (karyawan)"),
            ambil(r, "Iuran JHT (perusahaan)"), ambil(r, "Iuran JHT (karyawan)"),
            ambil(r, "Premi JKK (perusahaan)"), ambil(r, "Premi JKM (perusahaan)"),
            ambil(r, "Iuran JP (perusahaan)"), ambil(r, "Iuran JP (karyawan)")));
    }
    Ok((StatusCode::OK, [(header::CONTENT_TYPE, "text/csv; charset=utf-8")], csv))
}
