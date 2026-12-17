use axum::extract::State;
use axum::http::HeaderMap;
use axum::routing::post;
use axum::{Json, Router};
use futures::StreamExt;
use sqlx::PgPool;

use crate::repo;
use crate::AppState;
use common::dto::PaymentRequest;
use common::error::ApiError;
use common::events::OrderCreated;

pub fn router(state: AppState) -> Router {
    Router::new()
        .route("/payments", post(pay))
        .merge(common::health::router::<AppState>("payment-service"))
        .with_state(state)
}

async fn pay(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<PaymentRequest>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let key = headers
        .get("idempotency-key")
        .and_then(|value| value.to_str().ok())
        .unwrap_or("");
    if key != body.order_id.to_string() {
        return Err(ApiError::Validation(
            "Idempotency-Key must match the order id".into(),
        ));
    }
    let status = repo::process(
        &state.pool,
        &state.nats,
        body.order_id,
        body.amount_cents,
        body.decline,
        &body.email,
    )
    .await?;
    Ok(Json(serde_json::json!({
        "order_id": body.order_id,
        "status": status
    })))
}

pub async fn listen(pool: &PgPool, nats_url: &str) -> Result<(), ApiError> {
    let js = common::nats::connect(nats_url).await?;
    let stream = js
        .get_stream(common::events::STREAM_NAME)
        .await
        .map_err(|err| ApiError::Internal(format!("nats stream: {err}")))?;
    let consumer = stream
        .get_or_create_consumer(
            "payment-service",
            common::nats::pull_config("payment-service", repo::order_subject()),
        )
        .await
        .map_err(|err| ApiError::Internal(format!("nats consumer: {err}")))?;
    let mut messages = consumer
        .messages()
        .await
        .map_err(|err| ApiError::Internal(format!("nats messages: {err}")))?;
    tracing::info!("payment-service listening for orders");
    while let Some(next) = messages.next().await {
        let msg = next.map_err(|err| ApiError::Internal(format!("nats message: {err}")))?;
        let outcome = match serde_json::from_slice::<OrderCreated>(&msg.payload) {
            Ok(event) => {
                repo::process(
                    pool,
                    &js,
                    event.order_id,
                    event.amount_cents,
                    event.decline,
                    &event.email,
                )
                .await
                .map(|_| ())
            }
            Err(err) => {
                tracing::warn!(error = %err, "ignored order payload");
                Ok(())
            }
        };
        match outcome {
            Ok(()) => {
                let _ = msg.ack().await;
            }
            Err(err) => {
                tracing::error!(error = %err, "payment processing failed");
                let _ = msg
                    .ack_with(async_nats::jetstream::AckKind::Nak(None))
                    .await;
            }
        }
    }
    Err(ApiError::Internal("order subscription ended".into()))
}
