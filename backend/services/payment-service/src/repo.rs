use async_nats::jetstream::Context;
use sqlx::PgPool;
use uuid::Uuid;

use common::error::ApiError;
use common::events::{
    PaymentFailed, PaymentSucceeded, ORDER_CREATED, PAYMENT_FAILED, PAYMENT_SUCCEEDED,
};

fn map_db(err: sqlx::Error) -> ApiError {
    tracing::error!(error = %err, "database");
    ApiError::Internal("database error".into())
}

pub async fn process(
    pool: &PgPool,
    nats: &Context,
    order_id: Uuid,
    amount_cents: i32,
    decline: bool,
    email: &str,
) -> Result<String, ApiError> {
    if amount_cents < 0 {
        return Err(ApiError::Validation("invalid amount".into()));
    }
    let existing = sqlx::query_as::<_, (Uuid, String)>(
        "SELECT id, status FROM payments WHERE order_id = $1",
    )
    .bind(order_id)
    .fetch_optional(pool)
    .await
    .map_err(map_db)?;
    if let Some((payment_id, status)) = existing {
        publish(nats, payment_id, order_id, amount_cents, email, &status, "already processed").await?;
        return Ok(status);
    }

    let payment_id = Uuid::new_v4();
    let status = if decline { "FAILED" } else { "SUCCEEDED" };
    let inserted = sqlx::query(
        "INSERT INTO payments (id, order_id, status, amount_cents, email) VALUES ($1, $2, $3, $4, $5)",
    )
    .bind(payment_id)
    .bind(order_id)
    .bind(status)
    .bind(amount_cents)
    .bind(email)
    .execute(pool)
    .await;
    let payment_id = match inserted {
        Ok(_) => payment_id,
        Err(err) => {
            if let sqlx::Error::Database(db) = &err {
                if db.code().as_deref() == Some("23505") {
                    let (id, status) = sqlx::query_as::<_, (Uuid, String)>(
                        "SELECT id, status FROM payments WHERE order_id = $1",
                    )
                    .bind(order_id)
                    .fetch_one(pool)
                    .await
                    .map_err(map_db)?;
                    publish(nats, id, order_id, amount_cents, email, &status, "already processed").await?;
                    return Ok(status);
                }
            }
            return Err(map_db(err));
        }
    };
    let reason = if decline { "card declined" } else { "" };
    publish(nats, payment_id, order_id, amount_cents, email, status, reason).await?;
    Ok(status.to_string())
}

async fn publish(
    nats: &Context,
    payment_id: Uuid,
    order_id: Uuid,
    amount_cents: i32,
    email: &str,
    status: &str,
    reason: &str,
) -> Result<(), ApiError> {
    if status == "FAILED" {
        common::nats::publish_json(
            nats,
            PAYMENT_FAILED,
            &PaymentFailed {
                order_id,
                payment_id,
                email: email.to_string(),
                reason: reason.to_string(),
            },
        )
        .await
    } else {
        common::nats::publish_json(
            nats,
            PAYMENT_SUCCEEDED,
            &PaymentSucceeded {
                order_id,
                payment_id,
                email: email.to_string(),
                amount_cents,
            },
        )
        .await
    }
}

pub fn order_subject() -> &'static str {
    ORDER_CREATED
}
