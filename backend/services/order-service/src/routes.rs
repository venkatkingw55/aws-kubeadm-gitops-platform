use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode};
use axum::routing::{get, post};
use axum::{Json, Router};
use uuid::Uuid;

use crate::repo;
use crate::AppState;
use common::dto::{CheckoutRequest, Order};
use common::error::ApiError;

pub fn router(state: AppState) -> Router {
    Router::new()
        .route("/orders", get(list).post(create))
        .route("/orders/{id}", get(one))
        .route("/orders/{id}/ship", post(ship))
        .merge(common::health::router::<AppState>("order-service"))
        .with_state(state)
}

fn user_id(headers: &HeaderMap) -> Result<(Uuid, String), ApiError> {
    let id = headers
        .get("x-user-id")
        .and_then(|value| value.to_str().ok())
        .ok_or_else(|| ApiError::Unauthorized("sign in required".into()))?;
    let id = Uuid::parse_str(id).map_err(|_| ApiError::Unauthorized("sign in required".into()))?;
    let email = headers
        .get("x-user-email")
        .and_then(|value| value.to_str().ok())
        .unwrap_or("")
        .to_string();
    Ok((id, email))
}

async fn create(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<CheckoutRequest>,
) -> Result<(StatusCode, Json<Order>), ApiError> {
    let (user_id, email) = user_id(&headers)?;
    let key = headers
        .get("idempotency-key")
        .and_then(|value| value.to_str().ok())
        .unwrap_or("")
        .to_string();
    let order = repo::checkout(&state, user_id, &email, &key, body).await?;
    Ok((StatusCode::CREATED, Json(order)))
}

async fn list(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Vec<Order>>, ApiError> {
    let (user_id, _) = user_id(&headers)?;
    repo::list_for_user(&state.pool, user_id).await.map(Json)
}

async fn one(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
) -> Result<Json<Order>, ApiError> {
    let (user_id, _) = user_id(&headers)?;
    repo::get_for_user(&state.pool, user_id, id).await.map(Json)
}

async fn ship(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
) -> Result<Json<Order>, ApiError> {
    let (user_id, _) = user_id(&headers)?;
    repo::ship(&state.pool, user_id, id).await.map(Json)
}
