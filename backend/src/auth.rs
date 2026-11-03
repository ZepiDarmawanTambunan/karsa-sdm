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
pub struct AuthUser { pub id: i32, pub nama: String, pub email: String, pub peran: String }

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
        Ok(AuthUser { id: data.claims.sub, nama: data.claims.nama, email: data.claims.email, peran: data.claims.peran })
    }
}
