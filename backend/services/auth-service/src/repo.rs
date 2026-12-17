use argon2::password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString};
use argon2::Argon2;
use chrono::{Duration, Utc};
use rand::RngCore;
use sha2::{Digest, Sha256};
use sqlx::PgPool;
use uuid::Uuid;

use crate::AppState;
use common::dto::{AuthResponse, UserProfile};
use common::error::ApiError;
use common::jwt::{encode_token, ACCESS_TTL, REFRESH_TTL_SECS};

pub fn map_db(err: sqlx::Error) -> ApiError {
    if let sqlx::Error::Database(db) = &err {
        if db.code().as_deref() == Some("23505") {
            return ApiError::Conflict("email already registered".into());
        }
    }
    tracing::error!(error = %err, "database");
    ApiError::Internal("database error".into())
}

fn hash_password(password: &str) -> Result<String, ApiError> {
    let salt = SaltString::generate(&mut argon2::password_hash::rand_core::OsRng);
    Argon2::default()
        .hash_password(password.as_bytes(), &salt)
        .map(|hash| hash.to_string())
        .map_err(|err| ApiError::Internal(err.to_string()))
}

fn verify_password(password: &str, encoded: &str) -> bool {
    PasswordHash::new(encoded)
        .ok()
        .and_then(|parsed| {
            Argon2::default()
                .verify_password(password.as_bytes(), &parsed)
                .ok()
        })
        .is_some()
}

fn new_refresh_token() -> (String, String) {
    let mut bytes = [0u8; 32];
    rand::rngs::OsRng.fill_bytes(&mut bytes);
    let token = hex::encode(bytes);
    (token.clone(), token_hash(&token))
}

fn token_hash(token: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(token.as_bytes());
    hex::encode(hasher.finalize())
}

fn normalize_email(email: &str) -> String {
    email.trim().to_lowercase()
}

#[cfg(test)]
mod tests {
    use super::{hash_password, normalize_email, token_hash, verify_password};

    #[test]
    fn email_is_trimmed_and_lowercased_before_lookup() {
        assert_eq!(normalize_email("  Ada@Shop.Test "), "ada@shop.test");
    }

    #[test]
    fn a_password_verifies_only_against_its_own_hash() {
        let hash = hash_password("correct-horse").unwrap();
        assert!(verify_password("correct-horse", &hash));
        assert!(!verify_password("wrong-horse", &hash));
        assert!(!verify_password("correct-horse", "not-a-hash"));
    }

    #[test]
    fn refresh_tokens_are_stored_as_a_stable_hash() {
        assert_eq!(token_hash("abc"), token_hash("abc"));
        assert_ne!(token_hash("abc"), token_hash("abd"));
        assert_eq!(token_hash("abc").len(), 64);
    }
}

pub async fn register(state: &AppState, email: &str, password: &str) -> Result<AuthResponse, ApiError> {
    let email = normalize_email(email);
    if !email.contains('@') || email.len() > 200 {
        return Err(ApiError::Validation("enter a valid email".into()));
    }
    if password.len() < 8 {
        return Err(ApiError::Validation("password must be at least 8 characters".into()));
    }
    let id = Uuid::new_v4();
    let password_hash = hash_password(password)?;
    sqlx::query("INSERT INTO users (id, email, password_hash) VALUES ($1, $2, $3)")
        .bind(id)
        .bind(&email)
        .bind(password_hash)
        .execute(&state.pool)
        .await
        .map_err(map_db)?;
    issue(state, id, &email).await
}

pub async fn login(state: &AppState, email: &str, password: &str) -> Result<AuthResponse, ApiError> {
    let email = normalize_email(email);
    let row = sqlx::query_as::<_, (Uuid, String, String)>(
        "SELECT id, email, password_hash FROM users WHERE email = $1",
    )
    .bind(&email)
    .fetch_optional(&state.pool)
    .await
    .map_err(map_db)?;
    let Some((id, email, password_hash)) = row else {
        return Err(ApiError::Unauthorized("invalid email or password".into()));
    };
    if !verify_password(password, &password_hash) {
        return Err(ApiError::Unauthorized("invalid email or password".into()));
    }
    issue(state, id, &email).await
}

pub async fn refresh(state: &AppState, refresh_token: &str) -> Result<AuthResponse, ApiError> {
    let hash = token_hash(refresh_token);
    let row = sqlx::query_as::<_, (Uuid, Uuid, chrono::DateTime<Utc>)>(
        r#"SELECT rt.id, rt.user_id, rt.expires_at
           FROM refresh_tokens rt WHERE rt.token_hash = $1"#,
    )
    .bind(&hash)
    .fetch_optional(&state.pool)
    .await
    .map_err(map_db)?;
    let Some((token_id, user_id, expires_at)) = row else {
        return Err(ApiError::Unauthorized("invalid refresh token".into()));
    };
    if expires_at < Utc::now() {
        return Err(ApiError::Unauthorized("refresh token expired".into()));
    }
    let email = sqlx::query_scalar::<_, String>("SELECT email FROM users WHERE id = $1")
        .bind(user_id)
        .fetch_one(&state.pool)
        .await
        .map_err(map_db)?;
    sqlx::query("DELETE FROM refresh_tokens WHERE id = $1")
        .bind(token_id)
        .execute(&state.pool)
        .await
        .map_err(map_db)?;
    issue(state, user_id, &email).await
}

pub async fn profile(pool: &PgPool, user_id: Uuid) -> Result<UserProfile, ApiError> {
    sqlx::query_as::<_, (Uuid, String)>("SELECT id, email FROM users WHERE id = $1")
        .bind(user_id)
        .fetch_optional(pool)
        .await
        .map_err(map_db)?
        .map(|(id, email)| UserProfile { id, email })
        .ok_or_else(|| ApiError::NotFound("user not found".into()))
}

async fn issue(state: &AppState, user_id: Uuid, email: &str) -> Result<AuthResponse, ApiError> {
    let access_token = encode_token(user_id, email, &state.jwt_secret, ACCESS_TTL)?;
    let (refresh_token, refresh_hash) = new_refresh_token();
    let expires_at = Utc::now() + Duration::seconds(REFRESH_TTL_SECS);
    sqlx::query(
        "INSERT INTO refresh_tokens (id, user_id, token_hash, expires_at) VALUES ($1, $2, $3, $4)",
    )
    .bind(Uuid::new_v4())
    .bind(user_id)
    .bind(refresh_hash)
    .bind(expires_at)
    .execute(&state.pool)
    .await
    .map_err(map_db)?;
    Ok(AuthResponse {
        access_token,
        refresh_token,
        expires_in: ACCESS_TTL.as_secs() as i64,
        user: UserProfile {
            id: user_id,
            email: email.to_string(),
        },
    })
}
