use sqlx::PgPool;
use uuid::Uuid;

use common::dto::{StockChange, StockLevel};
use common::error::ApiError;

fn map_db(err: sqlx::Error) -> ApiError {
    tracing::error!(error = %err, "database");
    ApiError::Internal("database error".into())
}

pub async fn level(pool: &PgPool, product_id: Uuid) -> Result<StockLevel, ApiError> {
    let available = sqlx::query_scalar::<_, i32>("SELECT available FROM stock WHERE product_id = $1")
        .bind(product_id)
        .fetch_optional(pool)
        .await
        .map_err(map_db)?
        .ok_or_else(|| ApiError::NotFound("stock not found".into()))?;
    Ok(StockLevel {
        product_id,
        available,
    })
}

pub async fn batch(pool: &PgPool, product_ids: &[Uuid]) -> Result<Vec<StockLevel>, ApiError> {
    if product_ids.is_empty() {
        return Ok(Vec::new());
    }
    let rows = sqlx::query_as::<_, (Uuid, i32)>(
        "SELECT product_id, available FROM stock WHERE product_id = ANY($1)",
    )
    .bind(product_ids)
    .fetch_all(pool)
    .await
    .map_err(map_db)?;
    Ok(rows
        .into_iter()
        .map(|(product_id, available)| StockLevel {
            product_id,
            available,
        })
        .collect())
}

pub async fn reserve(pool: &PgPool, items: &[StockChange]) -> Result<(), ApiError> {
    validate(items)?;
    let mut tx = pool.begin().await.map_err(map_db)?;
    for item in items {
        let available = sqlx::query_scalar::<_, i32>(
            "SELECT available FROM stock WHERE product_id = $1 FOR UPDATE",
        )
        .bind(item.product_id)
        .fetch_optional(&mut *tx)
        .await
        .map_err(map_db)?
        .ok_or_else(|| ApiError::NotFound(format!("stock not found for {}", item.product_id)))?;
        if available < item.qty {
            return Err(ApiError::Conflict(format!(
                "not enough stock for {}",
                item.product_id
            )));
        }
        sqlx::query(
            "UPDATE stock SET available = available - $2, updated_at = now() WHERE product_id = $1",
        )
        .bind(item.product_id)
        .bind(item.qty)
        .execute(&mut *tx)
        .await
        .map_err(map_db)?;
    }
    tx.commit().await.map_err(map_db)?;
    Ok(())
}

pub async fn release(pool: &PgPool, items: &[StockChange]) -> Result<(), ApiError> {
    validate(items)?;
    let mut tx = pool.begin().await.map_err(map_db)?;
    for item in items {
        let updated = sqlx::query(
            "UPDATE stock SET available = available + $2, updated_at = now() WHERE product_id = $1",
        )
        .bind(item.product_id)
        .bind(item.qty)
        .execute(&mut *tx)
        .await
        .map_err(map_db)?;
        if updated.rows_affected() == 0 {
            return Err(ApiError::NotFound(format!(
                "stock not found for {}",
                item.product_id
            )));
        }
    }
    tx.commit().await.map_err(map_db)?;
    Ok(())
}

fn validate(items: &[StockChange]) -> Result<(), ApiError> {
    if items.is_empty() {
        return Err(ApiError::Validation("no stock changes".into()));
    }
    if items.iter().any(|item| item.qty <= 0 || item.qty > 20) {
        return Err(ApiError::Validation("quantity must be between 1 and 20".into()));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::validate;
    use common::dto::StockChange;
    use uuid::Uuid;

    fn change(qty: i32) -> StockChange {
        StockChange {
            product_id: Uuid::new_v4(),
            qty,
        }
    }

    #[test]
    fn reserve_quantity_is_between_one_and_twenty() {
        assert!(validate(&[]).is_err());
        assert!(validate(&[change(0)]).is_err());
        assert!(validate(&[change(1)]).is_ok());
        assert!(validate(&[change(20)]).is_ok());
        assert!(validate(&[change(21)]).is_err());
    }
}
