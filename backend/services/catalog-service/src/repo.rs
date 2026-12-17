use std::collections::HashMap;

use redis::aio::ConnectionManager;
use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use uuid::Uuid;

use crate::AppState;
use common::dto::{stock_label, Category, Product, ProductPage, StockBatchRequest, StockBatchResponse, UpsertProduct};
use common::error::ApiError;

#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
struct ProductRow {
    id: Uuid,
    category_id: Uuid,
    category_slug: String,
    category_name: String,
    name: String,
    description: String,
    price_cents: i32,
    rating: f64,
    specs: serde_json::Value,
}

fn map_db(err: sqlx::Error) -> ApiError {
    tracing::error!(error = %err, "database");
    ApiError::Internal("database error".into())
}

fn like_pattern(query: &str) -> String {
    let escaped = query
        .replace('\\', "\\\\")
        .replace('%', "\\%")
        .replace('_', "\\_");
    format!("%{escaped}%")
}

#[cfg(test)]
mod tests {
    use super::{like_pattern, validate};
    use common::dto::UpsertProduct;
    use uuid::Uuid;

    fn product() -> UpsertProduct {
        UpsertProduct {
            category_id: Uuid::new_v4(),
            name: "Trail Mug".into(),
            description: "Keeps coffee hot".into(),
            price_cents: 1800,
            rating: 4.5,
            specs: serde_json::json!({}),
        }
    }

    #[test]
    fn search_wildcards_are_escaped() {
        assert_eq!(like_pattern("100%"), "%100\\%%");
        assert_eq!(like_pattern("a_b"), "%a\\_b%");
    }

    #[test]
    fn a_product_needs_a_name_and_a_price() {
        assert!(validate(&product()).is_ok());
        let mut blank = product();
        blank.name = " ".into();
        assert!(validate(&blank).is_err());
        let mut priced = product();
        priced.price_cents = -1;
        assert!(validate(&priced).is_err());
    }
}

pub async fn categories(pool: &PgPool) -> Result<Vec<Category>, ApiError> {
    let rows = sqlx::query_as::<_, (Uuid, String, String)>(
        "SELECT id, slug, name FROM categories ORDER BY name",
    )
    .fetch_all(pool)
    .await
    .map_err(map_db)?;
    Ok(rows
        .into_iter()
        .map(|(id, slug, name)| Category { id, slug, name })
        .collect())
}

pub async fn list(
    state: &AppState,
    query: Option<&str>,
    category: Option<&str>,
    page: i64,
    limit: i64,
) -> Result<ProductPage, ApiError> {
    let version = cache_version(&state.redis).await;
    let cache_key = format!(
        "products:{version}:{}:{}:{page}:{limit}",
        query.unwrap_or(""),
        category.unwrap_or("")
    );
    if let Some(cached) = cache_get::<CachedList>(&state.redis, &cache_key).await {
        let items = attach_stock(state, cached.rows).await?;
        return Ok(ProductPage {
            items,
            page,
            limit,
            total: cached.total,
        });
    }
    let pattern = query.map(like_pattern);
    let offset = (page - 1) * limit;
    let rows = sqlx::query_as::<_, ProductRow>(
        r#"
        SELECT p.id, p.category_id, c.slug AS category_slug, c.name AS category_name,
               p.name, p.description, p.price_cents, p.rating, p.specs
        FROM products p
        JOIN categories c ON c.id = p.category_id
        WHERE ($1::text IS NULL OR p.name ILIKE $1 ESCAPE '\' OR p.description ILIKE $1 ESCAPE '\')
          AND ($2::text IS NULL OR c.slug = $2)
        ORDER BY p.name
        LIMIT $3 OFFSET $4
        "#,
    )
    .bind(&pattern)
    .bind(category)
    .bind(limit)
    .bind(offset)
    .fetch_all(&state.pool)
    .await
    .map_err(map_db)?;
    let total = sqlx::query_scalar::<_, i64>(
        r#"
        SELECT count(*)
        FROM products p
        JOIN categories c ON c.id = p.category_id
        WHERE ($1::text IS NULL OR p.name ILIKE $1 ESCAPE '\' OR p.description ILIKE $1 ESCAPE '\')
          AND ($2::text IS NULL OR c.slug = $2)
        "#,
    )
    .bind(&pattern)
    .bind(category)
    .fetch_one(&state.pool)
    .await
    .map_err(map_db)?;
    cache_set(
        &state.redis,
        &cache_key,
        &CachedList {
            rows: rows.clone(),
            total,
        },
    )
    .await;
    let items = attach_stock(state, rows).await?;
    Ok(ProductPage {
        items,
        page,
        limit,
        total,
    })
}

#[derive(Serialize, Deserialize)]
struct CachedList {
    rows: Vec<ProductRow>,
    total: i64,
}

pub async fn detail(state: &AppState, id: Uuid) -> Result<Product, ApiError> {
    let key = format!("product:{id}");
    if let Some(row) = cache_get::<ProductRow>(&state.redis, &key).await {
        let mut products = attach_stock(state, vec![row]).await?;
        return products.pop().ok_or_else(|| ApiError::NotFound("product not found".into()));
    }
    let row = sqlx::query_as::<_, ProductRow>(
        r#"
        SELECT p.id, p.category_id, c.slug AS category_slug, c.name AS category_name,
               p.name, p.description, p.price_cents, p.rating, p.specs
        FROM products p
        JOIN categories c ON c.id = p.category_id
        WHERE p.id = $1
        "#,
    )
    .bind(id)
    .fetch_optional(&state.pool)
    .await
    .map_err(map_db)?
    .ok_or_else(|| ApiError::NotFound("product not found".into()))?;
    cache_set(&state.redis, &key, &row).await;
    let mut products = attach_stock(state, vec![row]).await?;
    products.pop().ok_or_else(|| ApiError::NotFound("product not found".into()))
}

pub async fn create(state: &AppState, body: UpsertProduct) -> Result<Product, ApiError> {
    validate(&body)?;
    let id = Uuid::new_v4();
    sqlx::query(
        r#"INSERT INTO products (id, category_id, name, description, price_cents, rating, specs)
           VALUES ($1, $2, $3, $4, $5, $6, $7)"#,
    )
    .bind(id)
    .bind(body.category_id)
    .bind(body.name.trim())
    .bind(body.description.trim())
    .bind(body.price_cents)
    .bind(body.rating)
    .bind(&body.specs)
    .execute(&state.pool)
    .await
    .map_err(map_db)?;
    invalidate(&state.redis, id).await;
    detail(state, id).await
}

pub async fn update(state: &AppState, id: Uuid, body: UpsertProduct) -> Result<Product, ApiError> {
    validate(&body)?;
    let updated = sqlx::query(
        r#"UPDATE products
           SET category_id = $2, name = $3, description = $4, price_cents = $5, rating = $6, specs = $7
           WHERE id = $1"#,
    )
    .bind(id)
    .bind(body.category_id)
    .bind(body.name.trim())
    .bind(body.description.trim())
    .bind(body.price_cents)
    .bind(body.rating)
    .bind(&body.specs)
    .execute(&state.pool)
    .await
    .map_err(map_db)?;
    if updated.rows_affected() == 0 {
        return Err(ApiError::NotFound("product not found".into()));
    }
    invalidate(&state.redis, id).await;
    detail(state, id).await
}

fn validate(body: &UpsertProduct) -> Result<(), ApiError> {
    if body.name.trim().is_empty() || body.description.trim().is_empty() {
        return Err(ApiError::Validation("name and description are required".into()));
    }
    if body.price_cents < 0 || !(0.0..=5.0).contains(&body.rating) {
        return Err(ApiError::Validation("invalid price or rating".into()));
    }
    Ok(())
}

async fn attach_stock(state: &AppState, rows: Vec<ProductRow>) -> Result<Vec<Product>, ApiError> {
    let ids: Vec<Uuid> = rows.iter().map(|row| row.id).collect();
    let levels = stock_map(state, ids).await?;
    Ok(rows
        .into_iter()
        .map(|row| {
            let stock = levels.get(&row.id).copied().unwrap_or(0);
            Product {
                id: row.id,
                category_id: row.category_id,
                category_slug: row.category_slug,
                category_name: row.category_name,
                name: row.name,
                description: row.description,
                price_cents: row.price_cents,
                rating: row.rating,
                specs: row.specs,
                stock,
                stock_label: stock_label(stock),
            }
        })
        .collect())
}

async fn stock_map(state: &AppState, product_ids: Vec<Uuid>) -> Result<HashMap<Uuid, i32>, ApiError> {
    if product_ids.is_empty() {
        return Ok(HashMap::new());
    }
    let url = format!(
        "{}/stock/batch",
        state.inventory_url.trim_end_matches('/')
    );
    let response = state
        .http
        .post(url)
        .json(&StockBatchRequest { product_ids })
        .send()
        .await
        .map_err(|err| ApiError::Internal(format!("inventory: {err}")))?;
    if !response.status().is_success() {
        return Err(ApiError::Internal("inventory unavailable".into()));
    }
    let body: StockBatchResponse = response
        .json()
        .await
        .map_err(|err| ApiError::Internal(format!("inventory: {err}")))?;
    Ok(body
        .items
        .into_iter()
        .map(|item| (item.product_id, item.available))
        .collect())
}

async fn cache_version(redis: &ConnectionManager) -> i64 {
    let mut conn = redis.clone();
    redis::cmd("GET")
        .arg("products:ver")
        .query_async::<Option<i64>>(&mut conn)
        .await
        .ok()
        .flatten()
        .unwrap_or(0)
}

async fn cache_get<T: for<'de> Deserialize<'de>>(redis: &ConnectionManager, key: &str) -> Option<T> {
    let mut conn = redis.clone();
    let raw: Option<String> = redis::cmd("GET").arg(key).query_async(&mut conn).await.ok()?;
    raw.and_then(|value| serde_json::from_str(&value).ok())
}

async fn cache_set<T: Serialize>(redis: &ConnectionManager, key: &str, value: &T) {
    let Ok(raw) = serde_json::to_string(value) else {
        return;
    };
    let mut conn = redis.clone();
    let result = redis::cmd("SET")
        .arg(key)
        .arg(raw)
        .arg("EX")
        .arg(60)
        .query_async::<()>(&mut conn)
        .await;
    if let Err(err) = result {
        tracing::warn!(error = %err, "cache set failed");
    }
}

async fn invalidate(redis: &ConnectionManager, id: Uuid) {
    let mut conn = redis.clone();
    let _ = redis::cmd("INCR")
        .arg("products:ver")
        .query_async::<i64>(&mut conn)
        .await;
    let _ = redis::cmd("DEL")
        .arg(format!("product:{id}"))
        .query_async::<()>(&mut conn)
        .await;
}
