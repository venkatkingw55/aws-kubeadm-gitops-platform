use axum::routing::get;
use axum::{Json, Router};
use serde_json::json;

pub fn router<S>(service_name: &'static str) -> Router<S>
where
    S: Clone + Send + Sync + 'static,
{
    Router::new().route(
        "/health/docs",
        get(move || async move {
            Json(json!({
                "status": "ok",
                "service": service_name,
                "docs": "/health/docs"
            }))
        }),
    )
}
