use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum OrderStatus {
    #[serde(rename = "PENDING")]
    Pending,
    #[serde(rename = "CONFIRMED")]
    Confirmed,
    #[serde(rename = "FAILED")]
    Failed,
    #[serde(rename = "SHIPPED")]
    Shipped,
}

impl OrderStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            OrderStatus::Pending => "PENDING",
            OrderStatus::Confirmed => "CONFIRMED",
            OrderStatus::Failed => "FAILED",
            OrderStatus::Shipped => "SHIPPED",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "PENDING" => Some(OrderStatus::Pending),
            "CONFIRMED" => Some(OrderStatus::Confirmed),
            "FAILED" => Some(OrderStatus::Failed),
            "SHIPPED" => Some(OrderStatus::Shipped),
            _ => None,
        }
    }
}

#[derive(Debug, Serialize, Deserialize)]
pub struct RegisterRequest {
    pub email: String,
    pub password: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct LoginRequest {
    pub email: String,
    pub password: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct RefreshRequest {
    pub refresh_token: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct UserProfile {
    pub id: Uuid,
    pub email: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct AuthResponse {
    pub access_token: String,
    pub refresh_token: String,
    pub expires_in: i64,
    pub user: UserProfile,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Category {
    pub id: Uuid,
    pub slug: String,
    pub name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Product {
    pub id: Uuid,
    pub category_id: Uuid,
    pub category_slug: String,
    pub category_name: String,
    pub name: String,
    pub description: String,
    pub price_cents: i32,
    pub rating: f64,
    pub specs: serde_json::Value,
    pub stock: i32,
    pub stock_label: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct ProductPage {
    pub items: Vec<Product>,
    pub page: i64,
    pub limit: i64,
    pub total: i64,
}

#[derive(Debug, Deserialize)]
pub struct UpsertProduct {
    pub category_id: Uuid,
    pub name: String,
    pub description: String,
    pub price_cents: i32,
    pub rating: f64,
    pub specs: serde_json::Value,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct StockLevel {
    pub product_id: Uuid,
    pub available: i32,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct StockBatchRequest {
    pub product_ids: Vec<Uuid>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct StockBatchResponse {
    pub items: Vec<StockLevel>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StockChange {
    pub product_id: Uuid,
    pub qty: i32,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct StockChangeRequest {
    pub items: Vec<StockChange>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CartItem {
    pub product_id: Uuid,
    pub name: String,
    pub qty: i32,
    pub unit_price_cents: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Cart {
    pub items: Vec<CartItem>,
    pub subtotal_cents: i32,
}

#[derive(Debug, Deserialize)]
pub struct AddCartItem {
    pub product_id: Uuid,
    pub name: String,
    pub qty: i32,
    pub unit_price_cents: i32,
}

#[derive(Debug, Deserialize)]
pub struct UpdateCartItem {
    pub product_id: Uuid,
    pub qty: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ShippingAddress {
    pub full_name: String,
    pub line1: String,
    pub city: String,
    pub postal_code: String,
    pub country: String,
}

#[derive(Debug, Deserialize)]
pub struct CardInput {
    pub number: String,
    pub exp: String,
    pub cvc: String,
}

#[derive(Debug, Deserialize)]
pub struct CheckoutRequest {
    pub shipping: ShippingAddress,
    pub card: CardInput,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OrderItem {
    pub product_id: Uuid,
    pub name: String,
    pub qty: i32,
    pub unit_price_cents: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Order {
    pub id: Uuid,
    pub user_id: Uuid,
    pub status: OrderStatus,
    pub subtotal_cents: i32,
    pub card_last4: String,
    pub shipping: ShippingAddress,
    pub items: Vec<OrderItem>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Deserialize)]
pub struct PaymentRequest {
    pub order_id: Uuid,
    pub amount_cents: i32,
    pub decline: bool,
    pub email: String,
}

pub fn stock_label(available: i32) -> String {
    if available <= 0 {
        "Out of Stock".into()
    } else if available <= 5 {
        "Low Stock".into()
    } else {
        "In Stock".into()
    }
}

#[cfg(test)]
mod tests {
    use super::{stock_label, OrderStatus};

    #[test]
    fn stock_labels_follow_the_storefront_thresholds() {
        assert_eq!(stock_label(0), "Out of Stock");
        assert_eq!(stock_label(-1), "Out of Stock");
        assert_eq!(stock_label(1), "Low Stock");
        assert_eq!(stock_label(5), "Low Stock");
        assert_eq!(stock_label(6), "In Stock");
    }

    #[test]
    fn order_status_parses_the_stored_names() {
        assert_eq!(OrderStatus::parse("PENDING"), Some(OrderStatus::Pending));
        assert_eq!(OrderStatus::Confirmed.as_str(), "CONFIRMED");
        assert_eq!(OrderStatus::parse("cancelled"), None);
    }
}
