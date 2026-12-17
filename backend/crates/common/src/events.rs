use serde::{Deserialize, Serialize};
use uuid::Uuid;

pub const ORDER_CREATED: &str = "orders.created";
pub const PAYMENT_SUCCEEDED: &str = "payments.succeeded";
pub const PAYMENT_FAILED: &str = "payments.failed";
pub const STREAM_NAME: &str = "SHOP";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OrderCreated {
    pub order_id: Uuid,
    pub user_id: Uuid,
    pub email: String,
    pub amount_cents: i32,
    pub decline: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PaymentSucceeded {
    pub order_id: Uuid,
    pub payment_id: Uuid,
    pub email: String,
    pub amount_cents: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PaymentFailed {
    pub order_id: Uuid,
    pub payment_id: Uuid,
    pub email: String,
    pub reason: String,
}
