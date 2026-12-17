use axum::extract::{Path, Query, State};
use axum::routing::get;
use axum::{Json, Router};
use serde::Deserialize;
use uuid::Uuid;

use crate::repo;
use crate::AppState;
use common::dto::{Category, Product, ProductPage, UpsertProduct};
use common::error::ApiError;

#[derive(Deserialize)]
struct ListQuery {
    q: Option<String>,
    category: Option<String>,
    page: Option<i64>,
    limit: Option<i64>,
}

pub fn router(state: AppState) -> Router {
    Router::new()
        .route("/products", get(list).post(create))
        .route("/products/{id}", get(detail).put(update))
        .route("/categories", get(categories))
        .merge(common::health::router::<AppState>("catalog-service"))
        .with_state(state)
}

async fn categories(State(state): State<AppState>) -> Result<Json<Vec<Category>>, ApiError> {
    repo::categories(&state.pool).await.map(Json)
}

async fn list(
    State(state): State<AppState>,
    Query(query): Query<ListQuery>,
) -> Result<Json<ProductPage>, ApiError> {
    let page = query.page.unwrap_or(1).max(1);
    let limit = query.limit.unwrap_or(12).clamp(1, 48);
    let q = query.q.as_deref().map(str::trim).filter(|q| !q.is_empty());
    let category = query
        .category
        .as_deref()
        .map(str::trim)
        .filter(|slug| !slug.is_empty());
    repo::list(&state, q, category, page, limit).await.map(Json)
}

async fn detail(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<Json<Product>, ApiError> {
    repo::detail(&state, id).await.map(Json)
}

async fn create(
    State(state): State<AppState>,
    Json(body): Json<UpsertProduct>,
) -> Result<(axum::http::StatusCode, Json<Product>), ApiError> {
    let product = repo::create(&state, body).await?;
    Ok((axum::http::StatusCode::CREATED, Json(product)))
}

async fn update(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
    Json(body): Json<UpsertProduct>,
) -> Result<Json<Product>, ApiError> {
    repo::update(&state, id, body).await.map(Json)
}
