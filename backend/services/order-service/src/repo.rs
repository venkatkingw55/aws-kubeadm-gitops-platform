use chrono::{DateTime, Utc};
use sqlx::PgPool;
use uuid::Uuid;

use crate::AppState;
use common::dto::{
    Cart, CheckoutRequest, Order, OrderItem, OrderStatus, ShippingAddress, StockChange, StockChangeRequest,
};
use common::error::ApiError;
use common::events::{OrderCreated, ORDER_CREATED};

#[derive(sqlx::FromRow)]
struct OrderRow {
    id: Uuid,
    user_id: Uuid,
    status: String,
    subtotal_cents: i32,
    card_last4: String,
    shipping: serde_json::Value,
    created_at: DateTime<Utc>,
}

#[derive(sqlx::FromRow)]
struct ItemRow {
    order_id: Uuid,
    product_id: Uuid,
    name: String,
    qty: i32,
    unit_price_cents: i32,
}

fn map_db(err: sqlx::Error) -> ApiError {
    if let sqlx::Error::Database(db) = &err {
        if db.code().as_deref() == Some("23505") {
            return ApiError::Conflict("duplicate checkout".into());
        }
    }
    tracing::error!(error = %err, "database");
    ApiError::Internal("database error".into())
}

pub async fn checkout(
    state: &AppState,
    user_id: Uuid,
    email: &str,
    idempotency_key: &str,
    body: CheckoutRequest,
) -> Result<Order, ApiError> {
    if idempotency_key.trim().is_empty() || idempotency_key.len() > 80 {
        return Err(ApiError::Validation("idempotency key is required".into()));
    }
    validate_shipping(&body.shipping)?;
    let (last4, decline) = card(&body.card)?;
    if let Some(existing) = find_by_key(&state.pool, user_id, idempotency_key).await? {
        if existing.status == OrderStatus::Pending {
            publish(state, &existing, email, decline).await?;
            clear_cart(state, user_id).await;
        }
        return Ok(existing);
    }

    let cart = fetch_cart(state, user_id).await?;
    if cart.items.is_empty() {
        return Err(ApiError::Validation("cart is empty".into()));
    }
    let changes: Vec<StockChange> = cart
        .items
        .iter()
        .map(|item| StockChange {
            product_id: item.product_id,
            qty: item.qty,
        })
        .collect();
    reserve(state, &changes).await?;

    let order_id = Uuid::new_v4();
    let insert = insert_order(
        state,
        order_id,
        user_id,
        idempotency_key,
        &body.shipping,
        &last4,
        &cart,
    )
    .await;
    if let Err(err) = insert {
        let _ = release(state, &changes).await;
        return Err(err);
    }
    let order = load(&state.pool, order_id, Some(user_id)).await?;
    clear_cart(state, user_id).await;
    publish(state, &order, email, decline).await?;
    Ok(order)
}

pub async fn list_for_user(pool: &PgPool, user_id: Uuid) -> Result<Vec<Order>, ApiError> {
    let rows = sqlx::query_as::<_, OrderRow>(
        r#"SELECT id, user_id, status, subtotal_cents, card_last4, shipping, created_at
           FROM orders WHERE user_id = $1 ORDER BY created_at DESC"#,
    )
    .bind(user_id)
    .fetch_all(pool)
    .await
    .map_err(map_db)?;
    hydrate(pool, rows).await
}

pub async fn get_for_user(pool: &PgPool, user_id: Uuid, order_id: Uuid) -> Result<Order, ApiError> {
    load(pool, order_id, Some(user_id)).await
}

pub async fn ship(pool: &PgPool, user_id: Uuid, order_id: Uuid) -> Result<Order, ApiError> {
    let updated = sqlx::query(
        "UPDATE orders SET status = 'SHIPPED' WHERE id = $1 AND user_id = $2 AND status = 'CONFIRMED'",
    )
    .bind(order_id)
    .bind(user_id)
    .execute(pool)
    .await
    .map_err(map_db)?;
    if updated.rows_affected() == 0 {
        let existing = load(pool, order_id, Some(user_id)).await?;
        return Err(ApiError::Conflict(format!(
            "order is {}",
            existing.status.as_str()
        )));
    }
    load(pool, order_id, Some(user_id)).await
}

pub async fn apply_payment(pool: &PgPool, http: &reqwest::Client, inventory_url: &str, order_id: Uuid, success: bool) -> Result<(), ApiError> {
    let next = if success { "CONFIRMED" } else { "FAILED" };
    let updated = sqlx::query(
        "UPDATE orders SET status = $2 WHERE id = $1 AND status = 'PENDING'",
    )
    .bind(order_id)
    .bind(next)
    .execute(pool)
    .await
    .map_err(map_db)?;
    if updated.rows_affected() == 1 && !success {
        let order = load(pool, order_id, None).await?;
        let changes: Vec<StockChange> = order
            .items
            .into_iter()
            .map(|item| StockChange {
                product_id: item.product_id,
                qty: item.qty,
            })
            .collect();
        release_with(http, inventory_url, &changes).await?;
    }
    Ok(())
}

async fn find_by_key(pool: &PgPool, user_id: Uuid, key: &str) -> Result<Option<Order>, ApiError> {
    let row = sqlx::query_as::<_, OrderRow>(
        r#"SELECT id, user_id, status, subtotal_cents, card_last4, shipping, created_at
           FROM orders WHERE idempotency_key = $1"#,
    )
    .bind(key)
    .fetch_optional(pool)
    .await
    .map_err(map_db)?;
    let Some(row) = row else {
        return Ok(None);
    };
    if row.user_id != user_id {
        return Err(ApiError::Conflict("idempotency key already used".into()));
    }
    let mut orders = hydrate(pool, vec![row]).await?;
    Ok(orders.pop())
}

async fn insert_order(
    state: &AppState,
    order_id: Uuid,
    user_id: Uuid,
    idempotency_key: &str,
    shipping: &ShippingAddress,
    last4: &str,
    cart: &Cart,
) -> Result<(), ApiError> {
    let shipping_json = serde_json::to_value(shipping).map_err(|err| ApiError::Internal(err.to_string()))?;
    let mut tx = state.pool.begin().await.map_err(map_db)?;
    sqlx::query(
        r#"INSERT INTO orders (id, user_id, status, idempotency_key, shipping, card_last4, subtotal_cents)
           VALUES ($1, $2, 'PENDING', $3, $4, $5, $6)"#,
    )
    .bind(order_id)
    .bind(user_id)
    .bind(idempotency_key)
    .bind(shipping_json)
    .bind(last4)
    .bind(cart.subtotal_cents)
    .execute(&mut *tx)
    .await
    .map_err(map_db)?;
    for item in &cart.items {
        sqlx::query(
            r#"INSERT INTO order_items (id, order_id, product_id, name, qty, unit_price_cents)
               VALUES ($1, $2, $3, $4, $5, $6)"#,
        )
        .bind(Uuid::new_v4())
        .bind(order_id)
        .bind(item.product_id)
        .bind(&item.name)
        .bind(item.qty)
        .bind(item.unit_price_cents)
        .execute(&mut *tx)
        .await
        .map_err(map_db)?;
    }
    tx.commit().await.map_err(map_db)?;
    Ok(())
}

async fn load(pool: &PgPool, order_id: Uuid, user_id: Option<Uuid>) -> Result<Order, ApiError> {
    let row = sqlx::query_as::<_, OrderRow>(
        r#"SELECT id, user_id, status, subtotal_cents, card_last4, shipping, created_at
           FROM orders WHERE id = $1"#,
    )
    .bind(order_id)
    .fetch_optional(pool)
    .await
    .map_err(map_db)?
    .ok_or_else(|| ApiError::NotFound("order not found".into()))?;
    if user_id.is_some_and(|id| id != row.user_id) {
        return Err(ApiError::NotFound("order not found".into()));
    }
    let mut orders = hydrate(pool, vec![row]).await?;
    orders.pop().ok_or_else(|| ApiError::NotFound("order not found".into()))
}

async fn hydrate(pool: &PgPool, rows: Vec<OrderRow>) -> Result<Vec<Order>, ApiError> {
    if rows.is_empty() {
        return Ok(Vec::new());
    }
    let ids: Vec<Uuid> = rows.iter().map(|row| row.id).collect();
    let items = sqlx::query_as::<_, ItemRow>(
        r#"SELECT order_id, product_id, name, qty, unit_price_cents
           FROM order_items WHERE order_id = ANY($1)"#,
    )
    .bind(&ids)
    .fetch_all(pool)
    .await
    .map_err(map_db)?;
    Ok(rows
        .into_iter()
        .map(|row| {
            let order_items = items
                .iter()
                .filter(|item| item.order_id == row.id)
                .map(|item| OrderItem {
                    product_id: item.product_id,
                    name: item.name.clone(),
                    qty: item.qty,
                    unit_price_cents: item.unit_price_cents,
                })
                .collect();
            let status = OrderStatus::parse(&row.status).unwrap_or(OrderStatus::Pending);
            let shipping: ShippingAddress = serde_json::from_value(row.shipping).unwrap_or(ShippingAddress {
                full_name: String::new(),
                line1: String::new(),
                city: String::new(),
                postal_code: String::new(),
                country: String::new(),
            });
            Order {
                id: row.id,
                user_id: row.user_id,
                status,
                subtotal_cents: row.subtotal_cents,
                card_last4: row.card_last4,
                shipping,
                items: order_items,
                created_at: row.created_at,
            }
        })
        .collect())
}

async fn publish(state: &AppState, order: &Order, email: &str, decline: bool) -> Result<(), ApiError> {
    common::nats::publish_json(
        &state.nats,
        ORDER_CREATED,
        &OrderCreated {
            order_id: order.id,
            user_id: order.user_id,
            email: email.to_string(),
            amount_cents: order.subtotal_cents,
            decline,
        },
    )
    .await
}

async fn fetch_cart(state: &AppState, user_id: Uuid) -> Result<Cart, ApiError> {
    let url = format!("{}/cart", state.cart_url.trim_end_matches('/'));
    let response = state
        .http
        .get(url)
        .header("x-user-id", user_id.to_string())
        .send()
        .await
        .map_err(|err| ApiError::Internal(format!("cart: {err}")))?;
    if !response.status().is_success() {
        return Err(ApiError::Internal("cart unavailable".into()));
    }
    response
        .json()
        .await
        .map_err(|err| ApiError::Internal(format!("cart: {err}")))
}

async fn reserve(state: &AppState, items: &[StockChange]) -> Result<(), ApiError> {
    post_stock(state, "/reserve", items).await
}

async fn release(state: &AppState, items: &[StockChange]) -> Result<(), ApiError> {
    post_stock(state, "/release", items).await
}

async fn release_with(http: &reqwest::Client, inventory_url: &str, items: &[StockChange]) -> Result<(), ApiError> {
    let url = format!("{}{}", inventory_url.trim_end_matches('/'), "/release");
    let response = http
        .post(url)
        .json(&StockChangeRequest {
            items: items.to_vec(),
        })
        .send()
        .await
        .map_err(|err| ApiError::Internal(format!("inventory: {err}")))?;
    if !response.status().is_success() {
        let body = response.text().await.unwrap_or_default();
        return Err(ApiError::Internal(format!("inventory release failed: {body}")));
    }
    Ok(())
}

async fn post_stock(state: &AppState, path: &str, items: &[StockChange]) -> Result<(), ApiError> {
    let url = format!("{}{path}", state.inventory_url.trim_end_matches('/'));
    let response = state
        .http
        .post(url)
        .json(&StockChangeRequest {
            items: items.to_vec(),
        })
        .send()
        .await
        .map_err(|err| ApiError::Internal(format!("inventory: {err}")))?;
    if response.status().is_success() {
        return Ok(());
    }
    let status = response.status();
    let body = response.text().await.unwrap_or_default();
    if status == reqwest::StatusCode::CONFLICT {
        return Err(ApiError::Conflict("not enough stock".into()));
    }
    Err(ApiError::Internal(format!("inventory {status}: {body}")))
}

async fn clear_cart(state: &AppState, user_id: Uuid) {
    let url = format!("{}/cart", state.cart_url.trim_end_matches('/'));
    let result = state
        .http
        .delete(url)
        .header("x-user-id", user_id.to_string())
        .send()
        .await;
    if let Err(err) = result {
        tracing::warn!(error = %err, "cart clear failed");
    }
}

fn validate_shipping(address: &ShippingAddress) -> Result<(), ApiError> {
    let fields = [
        address.full_name.trim(),
        address.line1.trim(),
        address.city.trim(),
        address.postal_code.trim(),
        address.country.trim(),
    ];
    if fields.iter().any(|field| field.is_empty()) {
        return Err(ApiError::Validation("shipping address is incomplete".into()));
    }
    Ok(())
}

fn card(card: &common::dto::CardInput) -> Result<(String, bool), ApiError> {
    let digits: String = card.number.chars().filter(|c| c.is_ascii_digit()).collect();
    if digits.len() < 12 || digits.len() > 19 {
        return Err(ApiError::Validation("enter a card number".into()));
    }
    if card.exp.trim().len() < 4 || !(3..=4).contains(&card.cvc.trim().len()) {
        return Err(ApiError::Validation("enter card expiry and cvc".into()));
    }
    let last4 = digits[digits.len() - 4..].to_string();
    let decline = digits.ends_with("0000");
    Ok((last4, decline))
}

#[cfg(test)]
mod tests {
    use super::{card, validate_shipping};
    use common::dto::{CardInput, ShippingAddress};

    fn address() -> ShippingAddress {
        ShippingAddress {
            full_name: "Ada Lovelace".into(),
            line1: "1 Analytical Engine".into(),
            city: "London".into(),
            postal_code: "W1".into(),
            country: "UK".into(),
        }
    }

    #[test]
    fn a_card_ending_in_0000_declines_and_only_the_last_four_are_kept() {
        let (last4, decline) = card(&CardInput {
            number: "4242 4242 4242 0000".into(),
            exp: "12/30".into(),
            cvc: "123".into(),
        })
        .unwrap();
        assert_eq!(last4, "0000");
        assert!(decline);

        let (last4, decline) = card(&CardInput {
            number: "4242424242424242".into(),
            exp: "12/30".into(),
            cvc: "123".into(),
        })
        .unwrap();
        assert_eq!(last4, "4242");
        assert!(!decline);
    }

    #[test]
    fn a_short_card_number_is_rejected() {
        assert!(card(&CardInput {
            number: "4242".into(),
            exp: "12/30".into(),
            cvc: "123".into(),
        })
        .is_err());
    }

    #[test]
    fn shipping_requires_every_line() {
        assert!(validate_shipping(&address()).is_ok());
        let mut missing = address();
        missing.city = "  ".into();
        assert!(validate_shipping(&missing).is_err());
    }
}
