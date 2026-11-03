use crate::auth::{create_token, verify_password, AuthUser};
use crate::error::{require_email, require_non_empty, AppError, AppResult, ValidJson};
use crate::models::{LoginRequest, LoginResponse, UserPublic};
use crate::repositories::UserRepository;
use crate::AppState;
use axum::{extract::State, Json};

pub async fn login(State(st): State<AppState>, ValidJson(body): ValidJson<LoginRequest>) -> AppResult<Json<LoginResponse>> {
    require_email(&body.email)?;
    require_non_empty(&body.password, "password")?;
    let repo = UserRepository::new(st.db.clone());
    let user = repo.find_by_email(&body.email).await?
        .ok_or_else(|| AppError::Unauthorized("email atau password salah".into()))?;
    if !verify_password(&body.password, &user.password_hash) {
        return Err(AppError::Unauthorized("email atau password salah".into()));
    }
    let token = create_token(&st.jwt_secret, user.id, &user.nama, &user.email, &user.peran);
    Ok(Json(LoginResponse { token, user: UserPublic { id: user.id, nama: user.nama, email: user.email, peran: user.peran } }))
}

pub async fn me(user: AuthUser) -> Json<UserPublic> {
    Json(UserPublic { id: user.id, nama: user.nama, email: user.email, peran: user.peran })
}
