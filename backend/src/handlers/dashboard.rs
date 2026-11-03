use crate::auth::AuthUser;
use crate::error::AppResult;
use crate::models::DashboardResponse;
use crate::services::dashboard::get_dashboard;
use crate::AppState;
use axum::{extract::State, Json};

pub async fn dashboard(State(st): State<AppState>, _user: AuthUser) -> AppResult<Json<DashboardResponse>> {
    Ok(Json(get_dashboard(st.db.clone()).await?))
}
