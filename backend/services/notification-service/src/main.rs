use futures::StreamExt;
use tower_http::trace::TraceLayer;

use common::error::ApiError;
use common::events::{PaymentFailed, PaymentSucceeded, PAYMENT_FAILED, PAYMENT_SUCCEEDED};

#[tokio::main]
async fn main() {
    common::load_dotenv();
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()),
        )
        .init();
    let nats_url = common::required("NATS_URL");
    tokio::spawn(async move {
        loop {
            if let Err(err) = listen(&nats_url).await {
                tracing::error!(error = %err, "notification subscriber stopped");
            }
            tokio::time::sleep(std::time::Duration::from_secs(2)).await;
        }
    });
    let app = common::health::router::<()>("notification-service")
        .with_state(())
        .layer(TraceLayer::new_for_http());
    let port = 8087;
    let listener = tokio::net::TcpListener::bind(("0.0.0.0", port))
        .await
        .expect("bind");
    tracing::info!("notification-service listening on {port}");
    axum::serve(listener, app).await.expect("serve");
}

async fn listen(nats_url: &str) -> Result<(), ApiError> {
    let js = common::nats::connect(nats_url).await?;
    let stream = js
        .get_stream(common::events::STREAM_NAME)
        .await
        .map_err(|err| ApiError::Internal(format!("nats stream: {err}")))?;
    let consumer = stream
        .get_or_create_consumer(
            "notification-service",
            common::nats::pull_config("notification-service", "payments.>"),
        )
        .await
        .map_err(|err| ApiError::Internal(format!("nats consumer: {err}")))?;
    let mut messages = consumer
        .messages()
        .await
        .map_err(|err| ApiError::Internal(format!("nats messages: {err}")))?;
    tracing::info!("notification-service listening for payment events");
    while let Some(next) = messages.next().await {
        let msg = next.map_err(|err| ApiError::Internal(format!("nats message: {err}")))?;
        let subject = msg.subject.to_string();
        if subject == PAYMENT_SUCCEEDED {
            match serde_json::from_slice::<PaymentSucceeded>(&msg.payload) {
                Ok(event) => tracing::info!(
                    target: "notifications",
                    email = %event.email,
                    order_id = %event.order_id,
                    amount_cents = event.amount_cents,
                    "simulated email: payment receipt, order confirmed"
                ),
                Err(err) => tracing::warn!(error = %err, "ignored payment payload"),
            }
        } else if subject == PAYMENT_FAILED {
            match serde_json::from_slice::<PaymentFailed>(&msg.payload) {
                Ok(event) => tracing::info!(
                    target: "notifications",
                    email = %event.email,
                    order_id = %event.order_id,
                    reason = %event.reason,
                    "simulated email: payment failed, order was not confirmed"
                ),
                Err(err) => tracing::warn!(error = %err, "ignored payment payload"),
            }
        }
        let _ = msg.ack().await;
    }
    Err(ApiError::Internal("notification subscription ended".into()))
}
