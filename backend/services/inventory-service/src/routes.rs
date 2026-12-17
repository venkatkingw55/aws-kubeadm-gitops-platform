use axum::extract::{Path, State};
use axum::routing::{get, post};
use axum::{Json, Router};
use uuid::Uuid;

use crate::repo;
use crate::AppState;
use common::dto::{StockBatchRequest, StockBatchResponse, StockChangeRequest, StockLevel};
use common::error::ApiError;

pub fn router(state: AppState) -> Router {
    Router::new()
        .route("/stock/{product_id}", get(one))
        .route("/stock/batch", post(batch))
        .route("/reserve", post(reserve))
        .route("/release", post(release))
        .merge(common::health::router::<AppState>("inventory-service"))
        .with_state(state)
}

async fn one(
    State(state): State<AppState>,
    Path(product_id): Path<Uuid>,
) -> Result<Json<StockLevel>, ApiError> {
    repo::level(&state.pool, product_id).await.map(Json)
}

async fn batch(
    State(state): State<AppState>,
    Json(body): Json<StockBatchRequest>,
) -> Result<Json<StockBatchResponse>, ApiError> {
    let items = repo::batch(&state.pool, &body.product_ids).await?;
    Ok(Json(StockBatchResponse { items }))
}

async fn reserve(
    State(state): State<AppState>,
    Json(body): Json<StockChangeRequest>,
) -> Result<Json<serde_json::Value>, ApiError> {
    repo::reserve(&state.pool, &body.items).await?;
    Ok(Json(serde_json::json!({ "reserved": true })))
}

async fn release(
    State(state): State<AppState>,
    Json(body): Json<StockChangeRequest>,
) -> Result<Json<serde_json::Value>, ApiError> {
    repo::release(&state.pool, &body.items).await?;
    Ok(Json(serde_json::json!({ "released": true })))
}
