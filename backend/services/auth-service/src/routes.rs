use axum::extract::{FromRequestParts, State};
use axum::http::request::Parts;
use axum::routing::{get, post};
use axum::{Json, Router};
use uuid::Uuid;

use crate::repo;
use crate::AppState;
use common::dto::{AuthResponse, LoginRequest, RefreshRequest, RegisterRequest, UserProfile};
use common::error::ApiError;
use common::jwt::AuthUser;

pub fn router(state: AppState) -> Router {
    Router::new()
        .route("/register", post(register))
        .route("/login", post(login))
        .route("/refresh", post(refresh))
        .route("/me", get(me))
        .merge(common::health::router::<AppState>("auth-service"))
        .with_state(state)
}

async fn register(
    State(state): State<AppState>,
    Json(body): Json<RegisterRequest>,
) -> Result<Json<AuthResponse>, ApiError> {
    repo::register(&state, &body.email, &body.password)
        .await
        .map(Json)
}

async fn login(
    State(state): State<AppState>,
    Json(body): Json<LoginRequest>,
) -> Result<Json<AuthResponse>, ApiError> {
    repo::login(&state, &body.email, &body.password)
        .await
        .map(Json)
}

async fn refresh(
    State(state): State<AppState>,
    Json(body): Json<RefreshRequest>,
) -> Result<Json<AuthResponse>, ApiError> {
    repo::refresh(&state, &body.refresh_token).await.map(Json)
}

async fn me(
    State(state): State<AppState>,
    caller: Caller,
) -> Result<Json<UserProfile>, ApiError> {
    repo::profile(&state.pool, caller.0).await.map(Json)
}

struct Caller(Uuid);

impl FromRequestParts<AppState> for Caller {
    type Rejection = ApiError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        if let Some(value) = parts.headers.get("x-user-id").and_then(|v| v.to_str().ok()) {
            let id = Uuid::parse_str(value)
                .map_err(|_| ApiError::Unauthorized("sign in required".into()))?;
            return Ok(Caller(id));
        }
        let AuthUser(claims) = AuthUser::from_request_parts(parts, state).await?;
        Ok(Caller(claims.sub))
    }
}
