use async_nats::jetstream::consumer::{self, AckPolicy};
use async_nats::jetstream::stream;
use async_nats::jetstream::Context;

use crate::error::ApiError;
use crate::events::STREAM_NAME;

pub async fn connect(url: &str) -> Result<Context, ApiError> {
    let client = async_nats::connect(url)
        .await
        .map_err(|e| ApiError::Internal(format!("nats connect: {e}")))?;
    let js = async_nats::jetstream::new(client);
    let _ = js
        .get_or_create_stream(stream::Config {
            name: STREAM_NAME.to_string(),
            subjects: vec!["orders.>".into(), "payments.>".into()],
            ..Default::default()
        })
        .await
        .map_err(|e| ApiError::Internal(format!("nats stream: {e}")))?;
    Ok(js)
}

pub fn pull_config(durable: &str, filter: &str) -> consumer::pull::Config {
    consumer::pull::Config {
        durable_name: Some(durable.to_string()),
        filter_subject: filter.to_string(),
        ack_policy: AckPolicy::Explicit,
        ..Default::default()
    }
}

pub async fn publish_json<T: serde::Serialize>(
    js: &Context,
    subject: &str,
    body: &T,
) -> Result<(), ApiError> {
    let bytes = serde_json::to_vec(body).map_err(|e| ApiError::Internal(e.to_string()))?;
    js.publish(subject.to_string(), bytes.into())
        .await
        .map_err(|e| ApiError::Internal(format!("nats publish: {e}")))?
        .await
        .map_err(|e| ApiError::Internal(format!("nats ack: {e}")))?;
    Ok(())
}
