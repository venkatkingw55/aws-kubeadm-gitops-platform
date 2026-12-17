use std::collections::HashMap;

use axum::extract::{Path, State};
use axum::http::HeaderMap;
use axum::routing::get;
use axum::{Json, Router};
use redis::aio::ConnectionManager;
use uuid::Uuid;

use crate::AppState;
use common::dto::{AddCartItem, Cart, CartItem, UpdateCartItem};
use common::error::ApiError;

pub fn router(state: AppState) -> Router {
    Router::new()
        .route("/cart", get(get_cart).post(add_item).patch(update_item).delete(clear_cart))
        .route("/cart/items/{product_id}", axum::routing::delete(remove_item))
        .merge(common::health::router::<AppState>("cart-service"))
        .with_state(state)
}

fn owner(headers: &HeaderMap) -> Result<String, ApiError> {
    if let Some(value) = headers.get("x-user-id").and_then(|v| v.to_str().ok()) {
        let id = Uuid::parse_str(value).map_err(|_| ApiError::Unauthorized("sign in required".into()))?;
        return Ok(format!("cart:user:{id}"));
    }
    let session = headers
        .get("x-session-id")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    if (8..=64).contains(&session.len())
        && session
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-')
    {
        return Ok(format!("cart:session:{session}"));
    }
    Err(ApiError::Validation("missing cart session".into()))
}

async fn load(conn: &mut ConnectionManager, key: &str) -> Result<Vec<CartItem>, ApiError> {
    let map: HashMap<String, String> = redis::cmd("HGETALL")
        .arg(key)
        .query_async(conn)
        .await
        .map_err(|err| ApiError::Internal(err.to_string()))?;
    let mut items = Vec::new();
    for (_field, raw) in map {
        let item: CartItem = serde_json::from_str(&raw).map_err(|err| ApiError::Internal(err.to_string()))?;
        items.push(item);
    }
    items.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(items)
}

fn cart_from(items: Vec<CartItem>) -> Cart {
    let subtotal_cents = items
        .iter()
        .map(|item| item.qty.saturating_mul(item.unit_price_cents))
        .sum();
    Cart {
        items,
        subtotal_cents,
    }
}

#[cfg(test)]
mod tests {
    use super::{cart_from, owner};
    use axum::http::{HeaderMap, HeaderValue};
    use common::dto::CartItem;
    use uuid::Uuid;

    #[test]
    fn a_signed_in_user_owns_the_cart_even_when_a_session_is_present() {
        let user_id = Uuid::new_v4();
        let mut headers = HeaderMap::new();
        headers.insert(
            "x-user-id",
            HeaderValue::from_str(&user_id.to_string()).unwrap(),
        );
        headers.insert("x-session-id", HeaderValue::from_static("guest-session"));
        assert_eq!(owner(&headers).unwrap(), format!("cart:user:{user_id}"));
    }

    #[test]
    fn a_guest_session_must_be_a_safe_token() {
        let mut headers = HeaderMap::new();
        headers.insert("x-session-id", HeaderValue::from_static("guest-session"));
        assert_eq!(owner(&headers).unwrap(), "cart:session:guest-session");
        headers.insert("x-session-id", HeaderValue::from_static("bad id"));
        assert!(owner(&headers).is_err());
    }

    #[test]
    fn subtotal_is_the_sum_of_quantity_times_price() {
        let cart = cart_from(vec![
            CartItem {
                product_id: Uuid::new_v4(),
                name: "Mug".into(),
                qty: 2,
                unit_price_cents: 1800,
            },
            CartItem {
                product_id: Uuid::new_v4(),
                name: "Bottle".into(),
                qty: 1,
                unit_price_cents: 2400,
            },
        ]);
        assert_eq!(cart.subtotal_cents, 6000);
    }
}

async fn get_cart(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Cart>, ApiError> {
    let key = owner(&headers)?;
    let mut conn = state.redis.clone();
    let items = load(&mut conn, &key).await?;
    Ok(Json(cart_from(items)))
}

async fn add_item(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<AddCartItem>,
) -> Result<Json<Cart>, ApiError> {
    if body.qty <= 0 || body.qty > 20 || body.unit_price_cents < 0 || body.name.trim().is_empty() {
        return Err(ApiError::Validation("invalid cart item".into()));
    }
    let key = owner(&headers)?;
    let mut conn = state.redis.clone();
    let mut items = load(&mut conn, &key).await?;
    if let Some(existing) = items.iter_mut().find(|item| item.product_id == body.product_id) {
        existing.qty = (existing.qty + body.qty).min(20);
        existing.unit_price_cents = body.unit_price_cents;
        existing.name = body.name;
    } else {
        items.push(CartItem {
            product_id: body.product_id,
            name: body.name,
            qty: body.qty,
            unit_price_cents: body.unit_price_cents,
        });
    }
    save(&mut conn, &key, &items).await?;
    Ok(Json(cart_from(items)))
}

async fn update_item(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<UpdateCartItem>,
) -> Result<Json<Cart>, ApiError> {
    if body.qty < 0 || body.qty > 20 {
        return Err(ApiError::Validation("quantity must be between 0 and 20".into()));
    }
    let key = owner(&headers)?;
    let mut conn = state.redis.clone();
    let mut items = load(&mut conn, &key).await?;
    if body.qty == 0 {
        items.retain(|item| item.product_id != body.product_id);
    } else if let Some(existing) = items.iter_mut().find(|item| item.product_id == body.product_id) {
        existing.qty = body.qty;
    } else {
        return Err(ApiError::NotFound("item not in cart".into()));
    }
    save(&mut conn, &key, &items).await?;
    Ok(Json(cart_from(items)))
}

async fn remove_item(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(product_id): Path<Uuid>,
) -> Result<Json<Cart>, ApiError> {
    let key = owner(&headers)?;
    let mut conn = state.redis.clone();
    let mut items = load(&mut conn, &key).await?;
    items.retain(|item| item.product_id != product_id);
    save(&mut conn, &key, &items).await?;
    Ok(Json(cart_from(items)))
}

async fn clear_cart(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Cart>, ApiError> {
    let key = owner(&headers)?;
    let mut conn = state.redis.clone();
    redis::cmd("DEL")
        .arg(&key)
        .query_async::<()>(&mut conn)
        .await
        .map_err(|err| ApiError::Internal(err.to_string()))?;
    Ok(Json(Cart {
        items: Vec::new(),
        subtotal_cents: 0,
    }))
}

async fn save(conn: &mut ConnectionManager, key: &str, items: &[CartItem]) -> Result<(), ApiError> {
    redis::cmd("DEL")
        .arg(key)
        .query_async::<()>(&mut *conn)
        .await
        .map_err(|err| ApiError::Internal(err.to_string()))?;
    for item in items {
        let raw = serde_json::to_string(item).map_err(|err| ApiError::Internal(err.to_string()))?;
        redis::cmd("HSET")
            .arg(key)
            .arg(item.product_id.to_string())
            .arg(raw)
            .query_async::<()>(&mut *conn)
            .await
            .map_err(|err| ApiError::Internal(err.to_string()))?;
    }
    Ok(())
}
