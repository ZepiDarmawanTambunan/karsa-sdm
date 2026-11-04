use crate::error::AppError;
use argon2::{password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString}, Argon2};
use axum::{async_trait, extract::FromRequestParts, http::{header, request::Parts}};
use jsonwebtoken::{decode, encode, DecodingKey, EncodingKey, Header, Validation};
use serde::{Deserialize, Serialize};

pub fn hash_password(pw: &str) -> String {
    // Salt acak dari /dev/urandom (OsRng argon2 ter-gate feature di build ini).
    let mut bytes = [0u8; 16];
    if std::fs::File::open("/dev/urandom").and_then(|mut f| std::io::Read::read_exact(&mut f, &mut bytes)).is_err() {
        let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
        bytes = (nanos ^ (std::process::id() as u128) << 64).to_le_bytes();
    }
    let salt = SaltString::encode_b64(&bytes).expect("salt");
    Argon2::default().hash_password(pw.as_bytes(), &salt).expect("hash").to_string()
}
pub fn verify_password(pw: &str, hash: &str) -> bool {
    match PasswordHash::new(hash) {
        Ok(parsed) => Argon2::default().verify_password(pw.as_bytes(), &parsed).is_ok(),
        Err(_) => false,
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Claims { pub sub: i32, pub nama: String, pub email: String, pub peran: String, pub exp: usize }

pub fn create_token(secret: &str, id: i32, nama: &str, email: &str, peran: &str) -> String {
    let exp = (chrono::Utc::now() + chrono::Duration::hours(24)).timestamp() as usize;
    let claims = Claims { sub: id, nama: nama.to_string(), email: email.to_string(), peran: peran.to_string(), exp };
    encode(&Header::default(), &claims, &EncodingKey::from_secret(secret.as_bytes())).expect("jwt encode")
}

#[derive(Debug, Clone)]
pub struct AuthUser { pub id: i32, pub nama: String, pub email: String, pub peran: String, pub karyawan_id: Option<i32> }

#[async_trait]
impl FromRequestParts<crate::AppState> for AuthUser {
    type Rejection = AppError;
    async fn from_request_parts(parts: &mut Parts, state: &crate::AppState) -> Result<Self, Self::Rejection> {
        let raw = parts.headers.get(header::AUTHORIZATION)
            .and_then(|v| v.to_str().ok())
            .ok_or_else(|| AppError::Unauthorized("token tidak ada".into()))?;
        let token = raw.strip_prefix("Bearer ").ok_or_else(|| AppError::Unauthorized("format token salah".into()))?;
        let data = decode::<Claims>(token, &DecodingKey::from_secret(state.jwt_secret.as_bytes()), &Validation::default())
            .map_err(|_| AppError::Unauthorized("token tidak valid atau kedaluwarsa".into()))?;
        // Token dicek ke DATABASE di setiap request (lewat Repository):
        // akun yang sudah dihapus dari DB atau DINONAKTIFKAN Admin HR
        // langsung kehilangan akses — token lamanya mati seketika,
        // tanpa menunggu kedaluwarsa 24 jam. Identitas (nama/email/
        // peran) juga dibaca segar dari DB, jadi perubahan peran oleh
        // Admin langsung berlaku.
        let repo = crate::repositories::UserRepository::new(state.db.clone());
        let user = repo.find_by_id(data.claims.sub).await
            .map_err(AppError::from)?
            .ok_or_else(|| AppError::Unauthorized("sesi tidak valid; silakan login kembali".into()))?;
        if !user.aktif {
            return Err(AppError::Unauthorized("akun dinonaktifkan; hubungi Admin HR untuk mengaktifkan kembali".into()));
        }
        Ok(AuthUser { id: user.id, nama: user.nama, email: user.email, peran: user.peran, karyawan_id: user.karyawan_id })
    }
}
