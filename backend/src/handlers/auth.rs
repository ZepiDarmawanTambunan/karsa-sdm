use crate::auth::{create_token, hash_password, verify_password, AuthUser};
use crate::error::{require_email, require_non_empty, AppError, AppResult, ValidJson};
use crate::models::{GantiSandiInput, LoginRequest, LoginResponse, UserPublic};
use crate::repositories::UserRepository;
use crate::services::validasi;
use crate::AppState;
use axum::{extract::State, Json};
use serde_json::{json, Value};

pub async fn login(State(st): State<AppState>, ValidJson(body): ValidJson<LoginRequest>) -> AppResult<Json<LoginResponse>> {
    require_email(&body.email)?;
    require_non_empty(&body.password, "password")?;
    let repo = UserRepository::new(st.db.clone());
    let user = repo.find_by_email(&body.email).await?
        .ok_or_else(|| AppError::Unauthorized("email atau password salah".into()))?;
    if !verify_password(&body.password, &user.password_hash) {
        return Err(AppError::Unauthorized("email atau password salah".into()));
    }
    // Pesan khusus nonaktif HANYA setelah kredensial terbukti benar —
    // untuk email tak terdaftar / sandi salah pesannya tetap generik,
    // supaya status akun tidak bocor ke pihak yang tak berhak.
    if !user.aktif {
        return Err(AppError::Unauthorized("akun dinonaktifkan; hubungi Admin HR untuk mengaktifkan kembali".into()));
    }
    let token = create_token(&st.jwt_secret, user.id, &user.nama, &user.email, &user.peran);
    Ok(Json(LoginResponse { token, user: UserPublic { id: user.id, nama: user.nama, email: user.email, peran: user.peran, karyawan_id: user.karyawan_id } }))
}

pub async fn me(user: AuthUser) -> Json<UserPublic> {
    Json(UserPublic { id: user.id, nama: user.nama, email: user.email, peran: user.peran, karyawan_id: user.karyawan_id })
}

/// Ganti kata sandi SENDIRI oleh user yang sedang login
/// (PUT /api/auth/sandi). Sandi lama wajib benar (→ 401 bila salah),
/// sandi baru minimal 8 karakter dan harus berbeda dari yang lama.
/// Inilah jalur mandiri; jalur pemulihan bila lupa = reset oleh
/// Admin HR lewat manajemen akun (email belum tersambung).
pub async fn ganti_sandi(State(st): State<AppState>, user: AuthUser, ValidJson(body): ValidJson<GantiSandiInput>) -> AppResult<Json<Value>> {
    require_non_empty(&body.sandi_lama, "sandi_lama")?;
    let repo = UserRepository::new(st.db.clone());
    let akun = repo.find_by_id(user.id).await?
        .ok_or_else(|| AppError::Unauthorized("sesi tidak valid; silakan login kembali".into()))?;
    if !verify_password(&body.sandi_lama, &akun.password_hash) {
        return Err(AppError::Unauthorized("kata sandi lama salah".into()));
    }
    validasi::validasi_sandi(&body.sandi_baru, "sandi_baru")?;
    if body.sandi_baru == body.sandi_lama {
        return Err(AppError::bad("sandi baru harus berbeda dari sandi lama"));
    }
    repo.update_password(user.id, &hash_password(&body.sandi_baru)).await?
        .ok_or_else(|| AppError::not_found("akun tidak ditemukan"))?;
    Ok(Json(json!({ "ok": true, "pesan": "kata sandi berhasil diganti" })))
}
