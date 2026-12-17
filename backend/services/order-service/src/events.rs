use futures::StreamExt;
use reqwest::Client;
use sqlx::PgPool;

use crate::repo;
use common::error::ApiError;
use common::events::{PaymentFailed, PaymentSucceeded, PAYMENT_FAILED, PAYMENT_SUCCEEDED};

pub async fn listen(
    pool: &PgPool,
    http: &Client,
    inventory_url: &str,
    nats_url: &str,
) -> Result<(), ApiError> {
    let js = common::nats::connect(nats_url).await?;
    let stream = js
        .get_stream(common::events::STREAM_NAME)
        .await
        .map_err(|err| ApiError::Internal(format!("nats stream: {err}")))?;
    let consumer = stream
        .get_or_create_consumer(
            "order-service",
            common::nats::pull_config("order-service", "payments.>"),
        )
        .await
        .map_err(|err| ApiError::Internal(format!("nats consumer: {err}")))?;
    let mut messages = consumer
        .messages()
        .await
        .map_err(|err| ApiError::Internal(format!("nats messages: {err}")))?;
    tracing::info!("order-service listening for payment events");
    while let Some(next) = messages.next().await {
        let msg = next.map_err(|err| ApiError::Internal(format!("nats message: {err}")))?;
        let subject = msg.subject.to_string();
        let outcome = if subject == PAYMENT_SUCCEEDED {
            match serde_json::from_slice::<PaymentSucceeded>(&msg.payload) {
                Ok(event) => repo::apply_payment(pool, http, inventory_url, event.order_id, true).await,
                Err(err) => {
                    tracing::warn!(error = %err, "ignored payment payload");
                    Ok(())
                }
            }
        } else if subject == PAYMENT_FAILED {
            match serde_json::from_slice::<PaymentFailed>(&msg.payload) {
                Ok(event) => repo::apply_payment(pool, http, inventory_url, event.order_id, false).await,
                Err(err) => {
                    tracing::warn!(error = %err, "ignored payment payload");
                    Ok(())
                }
            }
        } else {
            Ok(())
        };
        match outcome {
            Ok(()) => {
                let _ = msg.ack().await;
            }
            Err(err) => {
                tracing::error!(error = %err, "payment event failed");
                let _ = msg
                    .ack_with(async_nats::jetstream::AckKind::Nak(None))
                    .await;
            }
        }
    }
    Err(ApiError::Internal("payment subscription ended".into()))
}
