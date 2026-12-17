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
        }        ),
    )
}

#[cfg(test)]
mod tests {
    use super::router;
    use axum::body::Body;
    use axum::http::Request;
    use http_body_util::BodyExt;
    use tower::ServiceExt;

    #[tokio::test]
    async fn health_docs_names_the_service() {
        let response = router::<()>("catalog-service")
            .oneshot(
                Request::builder()
                    .uri("/health/docs")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), axum::http::StatusCode::OK);
        let bytes = response.into_body().collect().await.unwrap().to_bytes();
        let body: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(body["status"], "ok");
        assert_eq!(body["service"], "catalog-service");
        assert_eq!(body["docs"], "/health/docs");
    }
}
