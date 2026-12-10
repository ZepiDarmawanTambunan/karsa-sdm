use crate::auth::AuthUser;
use crate::error::{AppError, AppResult, ValidJson, ValidQuery};
use crate::models::{KaryawanInput, KaryawanResponse, StatusInput};
use crate::repositories::KaryawanRepository;
use crate::services::validasi;
use crate::AppState;
use axum::{extract::{Path, State}, Json};
use serde::Deserialize;

#[derive(Deserialize)]
pub struct ListQuery { pub search: Option<String>, pub divisi: Option<String>, pub status: Option<String>, pub cabang_id: Option<i32> }

fn wajib_admin(user: &AuthUser) -> AppResult<()> {
    if user.peran != "Admin HR" {
        return Err(AppError::Forbidden("hanya Admin HR yang boleh mengelola data master karyawan".into()));
    }
    Ok(())
}

pub async fn list(State(st): State<AppState>, user: AuthUser, ValidQuery(q): ValidQuery<ListQuery>) -> AppResult<Json<Vec<KaryawanResponse>>> {
    // Query tervalidasi: status bila diisi harus anggota enum.
    if let Some(s) = &q.status { if !s.is_empty() { validasi::validasi_status_karyawan(s)?; } }
    let repo = KaryawanRepository::new(st.db.clone());
    // Self-service: peran Karyawan hanya melihat datanya sendiri —
    // daftar ini memuat gaji pokok semua orang, jadi tidak dibuka
    // untuk peran Karyawan (pola yang sama seperti daftar payroll).
    if user.peran == "Karyawan" {
        let own = match user.karyawan_id {
            Some(id) => repo.find_by_id(id).await?.into_iter().collect(),
            None => Vec::new(),
        };
        return Ok(Json(own));
    }
    Ok(Json(repo.list_cabang(q.search.as_deref(), q.divisi.as_deref(), q.status.as_deref(), q.cabang_id).await?))
}
pub async fn get_one(State(st): State<AppState>, user: AuthUser, Path(raw): Path<String>) -> AppResult<Json<KaryawanResponse>> {
    let id = validasi::parse_id(&raw, "id karyawan")?;
    if user.peran == "Karyawan" && user.karyawan_id != Some(id) {
        return Err(AppError::Forbidden("akun Karyawan hanya dapat melihat data karyawan miliknya sendiri".into()));
    }
    let repo = KaryawanRepository::new(st.db.clone());
    repo.find_by_id(id).await?.map(Json).ok_or_else(|| AppError::not_found("karyawan tidak ditemukan"))
}
/// Atasan langsung (migrasi 012): bila diisi harus karyawan yang
/// ada (404) dan bukan diri sendiri (400).
async fn cek_atasan(st: &AppState, atasan_id: Option<i32>, diri_sendiri: Option<i32>) -> AppResult<()> {
    if let Some(a) = atasan_id {
        if diri_sendiri == Some(a) {
            return Err(AppError::bad("karyawan tidak dapat menjadi atasan bagi dirinya sendiri"));
        }
        KaryawanRepository::new(st.db.clone()).find_by_id(a).await?
            .ok_or_else(|| AppError::not_found("karyawan atasan tidak ditemukan"))?;
    }
    Ok(())
}

/// Cabang (migrasi 018): bila diisi harus cabang yang ada (404).
async fn cek_cabang(st: &AppState, cabang_id: Option<i32>) -> AppResult<()> {
    if let Some(c) = cabang_id {
        crate::repositories::CabangRepository::new(st.db.clone()).find_by_id(c).await?
            .ok_or_else(|| AppError::not_found("cabang tidak ditemukan"))?;
    }
    Ok(())
}

pub async fn create(State(st): State<AppState>, user: AuthUser, ValidJson(body): ValidJson<KaryawanInput>) -> AppResult<Json<KaryawanResponse>> {
    wajib_admin(&user)?;
    // Validator lapisan Service berjalan SEBELUM Repository disentuh.
    validasi::validasi_karyawan(&body)?;
    let repo = KaryawanRepository::new(st.db.clone());
    // Keunikan email karyawan → 409 CONFLICT.
    if repo.find_by_email(&body.email).await?.is_some() {
        return Err(validasi::error_email_duplikat());
    }
    cek_atasan(&st, body.atasan_id, None).await?;
    cek_cabang(&st, body.cabang_id).await?;
    let dibuat = repo.create(&body).await?;
    crate::services::audit::catat(&crate::repositories::AuditRepository::new(st.db.clone()), Some(&user),
        "BUAT", "karyawan", Some(dibuat.id),
        format!("Membuat karyawan {} ({})", dibuat.nama, dibuat.divisi)).await;
    Ok(Json(dibuat))
}
pub async fn update(State(st): State<AppState>, user: AuthUser, Path(raw): Path<String>, ValidJson(body): ValidJson<KaryawanInput>) -> AppResult<Json<KaryawanResponse>> {
    wajib_admin(&user)?;
    let id = validasi::parse_id(&raw, "id karyawan")?;
    validasi::validasi_karyawan(&body)?;
    let repo = KaryawanRepository::new(st.db.clone());
    if let Some(lain) = repo.find_by_email(&body.email).await? {
        if lain.id != id { return Err(validasi::error_email_duplikat()); }
    }
    cek_atasan(&st, body.atasan_id, Some(id)).await?;
    cek_cabang(&st, body.cabang_id).await?;
    let diubah = repo.update(id, &body).await?.ok_or_else(|| AppError::not_found("karyawan tidak ditemukan"))?;
    crate::services::audit::catat(&crate::repositories::AuditRepository::new(st.db.clone()), Some(&user),
        "UBAH", "karyawan", Some(diubah.id),
        format!("Mengubah data karyawan {}", diubah.nama)).await;
    Ok(Json(diubah))
}
/// Daftar divisi DINAMIS dari database (distinct kolom divisi karyawan).
/// Dipakai filter & form di frontend agar tidak ada daftar divisi hardcode.
pub async fn divisi_list(State(st): State<AppState>, _u: AuthUser) -> AppResult<Json<Vec<String>>> {
    let repo = KaryawanRepository::new(st.db.clone());
    Ok(Json(repo.list_divisi().await?))
}

/// DELETE /karyawan/:id tidak lagi menghapus apa pun: selalu 405 dengan
/// penjelasan, dalam format error tunggal API.
pub async fn hapus_tidak_didukung() -> axum::response::Response {
    use axum::response::IntoResponse;
    AppError::respons(axum::http::StatusCode::METHOD_NOT_ALLOWED, "METHOD_NOT_ALLOWED",
        "Karyawan tidak dapat dihapus karena memiliki riwayat terkait. Gunakan perubahan status menjadi Nonaktif.")
        .into_response()
}

/// Ubah status karyawan — PENGGANTI fitur hapus. Karyawan yang berelasi
/// (absensi, cuti, payroll, kinerja, onboarding) tidak dihapus, melainkan
/// dinonaktifkan: riwayatnya tetap utuh. Hanya Admin HR yang boleh
/// (peran lain 403 — pola yang sama seperti persetujuan cuti).
pub async fn update_status(State(st): State<AppState>, user: AuthUser, Path(raw): Path<String>, ValidJson(body): ValidJson<StatusInput>) -> AppResult<Json<KaryawanResponse>> {
    let id = validasi::parse_id(&raw, "id karyawan")?;
    if user.peran != "Admin HR" {
        return Err(AppError::Forbidden("hanya Admin HR yang boleh mengaktifkan/menonaktifkan karyawan".into()));
    }
    validasi::validasi_status_karyawan(&body.status)?;
    let repo = KaryawanRepository::new(st.db.clone());
    let diubah = repo.update_status(id, &body.status).await?.ok_or_else(|| AppError::not_found("karyawan tidak ditemukan"))?;
    crate::services::audit::catat(&crate::repositories::AuditRepository::new(st.db.clone()), Some(&user),
        "STATUS", "karyawan", Some(diubah.id),
        format!("Mengubah status karyawan {} menjadi {}", diubah.nama, body.status)).await;
    Ok(Json(diubah))
}

// ---------- Impor Karyawan CSV (Admin HR) ----------

/// Template CSV impor: kolom sama dengan form karyawan inti.
/// Unduh sebagai berkas teks (dipakai juga tautan di UI).
pub async fn template_impor() -> impl axum::response::IntoResponse {
    let isi = "nama;email;telepon;divisi;jabatan;tanggal_masuk;gaji_pokok;status_ptkp;jenis_kelamin;provinsi;kabupaten_kota;atasan_email\n\
Contoh Nama;contoh@perusahaan.id;081234567890;Operasional;Staf;2026-01-05;6000000;TK/0;L;Jambi;Kota Jambi;atasan@perusahaan.id\n";
    (axum::http::StatusCode::OK,
     [(axum::http::header::CONTENT_TYPE, "text/csv; charset=utf-8"),
      (axum::http::header::CONTENT_DISPOSITION, "attachment; filename=\"template-impor-karyawan.csv\"")],
     isi)
}

/// Parser CSV sederhana: pemisah ';' atau ',' (dari baris header),
/// mendukung field berpetik ganda ("...") dengan "" sebagai escape.
fn parse_csv(teks: &str, pemisah: char) -> Vec<Vec<String>> {
    let mut baris: Vec<Vec<String>> = Vec::new();
    let mut cur: Vec<String> = Vec::new();
    let mut field = String::new();
    let mut dalam_petik = false;
    let mut chars = teks.chars().peekable();
    let mut ada_isi = false;
    while let Some(c) = chars.next() {
        if dalam_petik {
            if c == '"' {
                if chars.peek() == Some(&'"') { chars.next(); field.push('"'); }
                else { dalam_petik = false; }
            } else { field.push(c); }
        } else if c == '"' && field.is_empty() {
            dalam_petik = true; ada_isi = true;
        } else if c == pemisah {
            cur.push(std::mem::take(&mut field)); ada_isi = true;
        } else if c == '\r' {
            // abaikan
        } else if c == '\n' {
            cur.push(std::mem::take(&mut field));
            baris.push(std::mem::take(&mut cur)); ada_isi = false;
        } else { field.push(c); ada_isi = true; }
    }
    if ada_isi || !field.is_empty() || !cur.is_empty() {
        cur.push(field);
        baris.push(cur);
    }
    baris.into_iter().filter(|b| !(b.len() == 1 && b[0].trim().is_empty())).collect()
}

/// POST /karyawan/impor — unggah CSV (multipart, field "file").
/// Setiap baris divalidasi dengan validator yang sama seperti
/// form; baris gagal dicatat di laporan dan TIDAK membatalkan
/// baris lain. Divisi baru otomatis berlaku (divisi adalah teks
/// bebas dari data karyawan, sama seperti form).
pub async fn impor(State(st): State<AppState>, user: AuthUser, mut multipart: axum::extract::Multipart) -> AppResult<Json<crate::models::ImporHasil>> {
    if user.peran != "Admin HR" {
        return Err(AppError::Forbidden("hanya Admin HR yang boleh mengimpor karyawan".into()));
    }
    let mut bytes: Vec<u8> = Vec::new();
    while let Some(field) = multipart.next_field().await.map_err(|e| AppError::bad(format!("multipart tidak valid: {e}")))? {
        if field.name() == Some("file") {
            let data = field.bytes().await.map_err(|e| AppError::bad(format!("berkas tidak terbaca: {e}")))?;
            if data.len() > 2 * 1024 * 1024 {
                return Err(AppError::PayloadTooLarge("ukuran berkas impor melebihi batas maksimal 2 MB".into()));
            }
            bytes = data.to_vec();
        }
    }
    if bytes.is_empty() {
        return Err(AppError::bad("berkas CSV wajib dilampirkan pada field 'file'"));
    }
    let teks = String::from_utf8(bytes).map_err(|_| AppError::bad("berkas harus teks CSV (UTF-8)"))?;
    let teks = teks.trim_start_matches('\u{feff}');
    let baris_pertama = teks.lines().next().unwrap_or("");
    let pemisah = if baris_pertama.contains(';') { ';' } else { ',' };
    let semua = parse_csv(teks, pemisah);
    if semua.is_empty() {
        return Err(AppError::bad("berkas CSV kosong"));
    }
    let header: Vec<String> = semua[0].iter().map(|h| h.trim().to_lowercase()).collect();
    let idx = |nama: &str| header.iter().position(|h| h == nama);
    let (Some(i_nama), Some(i_email), Some(i_divisi), Some(i_jabatan), Some(i_masuk), Some(i_gaji)) =
        (idx("nama"), idx("email"), idx("divisi"), idx("jabatan"), idx("tanggal_masuk"), idx("gaji_pokok"))
    else {
        return Err(AppError::bad("header CSV tidak lengkap: wajib ada nama, email, divisi, jabatan, tanggal_masuk, gaji_pokok (unduh template untuk contoh)"));
    };
    let ambil = |baris: &[String], i: Option<usize>| -> Option<String> {
        i.and_then(|i| baris.get(i)).map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
    };
    let repo = KaryawanRepository::new(st.db.clone());
    let mut rincian: Vec<crate::models::ImporBarisHasil> = Vec::new();
    let (mut berhasil, mut gagal) = (0usize, 0usize);
    for (n, baris) in semua.iter().skip(1).enumerate() {
        let nomor = n + 2; // baris 1 = header
        let hasil: AppResult<String> = async {
            let nama = ambil(baris, Some(i_nama)).ok_or_else(|| AppError::bad("nama wajib diisi"))?;
            let email = ambil(baris, Some(i_email)).ok_or_else(|| AppError::bad("email wajib diisi"))?;
            let gaji: i64 = ambil(baris, Some(i_gaji))
                .and_then(|s| s.replace(['.', ' '], "").parse::<i64>().ok())
                .ok_or_else(|| AppError::bad("gaji_pokok harus angka"))?;
            // Atasan opsional: cocokkan lewat email karyawan.
            let atasan_id = match ambil(baris, idx("atasan_email")) {
                Some(em) => Some(repo.find_by_email(&em).await?
                    .ok_or_else(|| AppError::bad(format!("atasan dengan email {em} tidak ditemukan")))?.id),
                None => None,
            };
            let input = KaryawanInput {
                nama: nama.clone(), email: email.clone(),
                telepon: ambil(baris, idx("telepon")),
                divisi: ambil(baris, Some(i_divisi)).ok_or_else(|| AppError::bad("divisi wajib diisi"))?,
                jabatan: ambil(baris, Some(i_jabatan)).ok_or_else(|| AppError::bad("jabatan wajib diisi"))?,
                tanggal_masuk: ambil(baris, Some(i_masuk)).ok_or_else(|| AppError::bad("tanggal_masuk wajib diisi"))?,
                gaji_pokok: gaji, status: None,
                status_ptkp: ambil(baris, idx("status_ptkp")),
                npwp: None, kelas_risiko_jkk: None,
                ikut_bpjs_kes: None, ikut_bpjs_tk: None,
                nama_bank: None, rekening_bank: None,
                atasan_id,
                jenis_kelamin: ambil(baris, idx("jenis_kelamin")),
                provinsi: ambil(baris, idx("provinsi")),
                kabupaten_kota: ambil(baris, idx("kabupaten_kota")),
                cabang_id: None,
            };
            validasi::validasi_karyawan(&input)?;
            if repo.find_by_email(&input.email).await?.is_some() {
                return Err(validasi::error_email_duplikat());
            }
            let dibuat = repo.create(&input).await?;
            Ok(format!("{} tersimpan (id {})", dibuat.nama, dibuat.id))
        }.await;
        match hasil {
            Ok(pesan) => { berhasil += 1; rincian.push(crate::models::ImporBarisHasil { baris: nomor, berhasil: true, pesan }); }
            Err(e) => {
                gagal += 1;
                let pesan = match &e { AppError::BadRequest(m) | AppError::Conflict(m) | AppError::NotFound(m) => m.clone(), _ => "kesalahan server".to_string() };
                rincian.push(crate::models::ImporBarisHasil { baris: nomor, berhasil: false, pesan });
            }
        }
    }
    let total = rincian.len();
    crate::services::audit::catat(&crate::repositories::AuditRepository::new(st.db.clone()), Some(&user),
        "IMPOR", "karyawan", None,
        format!("Impor CSV karyawan: {berhasil} berhasil, {gagal} gagal dari {total} baris")).await;
    Ok(Json(crate::models::ImporHasil { total, berhasil, gagal, rincian }))
}
