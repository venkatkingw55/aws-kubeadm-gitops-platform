use std::net::SocketAddr;

use axum::body::Body;
use axum::extract::{ConnectInfo, Request, State};
use axum::http::{HeaderMap, HeaderName, HeaderValue, Method, Response, StatusCode};
use axum::response::IntoResponse;
use axum::routing::any;
use axum::Router;
use http_body_util::BodyExt;
use redis::aio::ConnectionManager;

use crate::AppState;
use common::error::ApiError;
use common::jwt::decode_token;

const HOP: &[&str] = &[
    "connection",
    "keep-alive",
    "proxy-authenticate",
    "proxy-authorization",
    "te",
    "trailers",
    "transfer-encoding",
    "upgrade",
    "host",
    "content-length",
];

pub fn router(state: AppState) -> Router {
    Router::new()
        .merge(common::health::router::<AppState>("api-gateway"))
        .route("/api/{*path}", any(proxy))
        .with_state(state)
}

async fn proxy(
    State(state): State<AppState>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    req: Request,
) -> Response<Body> {
    let ip = client_ip(req.headers(), addr);
    if let Err(err) = rate_limit(&state.redis, &ip).await {
        return err.into_response();
    }
    let method = req.method().clone();
    let path_and_query = req
        .uri()
        .path_and_query()
        .map(|value| value.as_str().to_string())
        .unwrap_or_else(|| "/".into());
    let path = path_and_query.split('?').next().unwrap_or("/");
    if blocked(&method, path) {
        return ApiError::NotFound("not found".into()).into_response();
    }
    let Some(upstream) = upstream(&state, &path_and_query) else {
        return ApiError::NotFound("not found".into()).into_response();
    };
    let protected = path == "/api/auth/me" || path.starts_with("/api/orders");
    let claims = match bearer(req.headers(), &state.jwt_secret) {
        Ok(claims) => claims,
        Err(err) if protected => return err.into_response(),
        Err(_) => None,
    };
    if protected && claims.is_none() {
        return ApiError::Unauthorized("sign in required".into()).into_response();
    }

    let headers = forward_headers(req.headers(), claims.as_ref());
    let body = match req.into_body().collect().await {
        Ok(collected) => collected.to_bytes(),
        Err(err) => return ApiError::Internal(err.to_string()).into_response(),
    };
    let reqwest_method = match reqwest::Method::from_bytes(method.as_str().as_bytes()) {
        Ok(method) => method,
        Err(err) => return ApiError::Internal(err.to_string()).into_response(),
    };
    let mut builder = state.http.request(reqwest_method, &upstream).headers(headers);
    if !body.is_empty() {
        builder = builder.body(body);
    }
    let upstream_response = match builder.send().await {
        Ok(response) => response,
        Err(err) => {
            tracing::error!(error = %err, %upstream, "upstream request failed");
            return ApiError::Internal("upstream unavailable".into()).into_response();
        }
    };
    let status = StatusCode::from_u16(upstream_response.status().as_u16())
        .unwrap_or(StatusCode::BAD_GATEWAY);
    let mut response_headers = HeaderMap::new();
    for (name, value) in upstream_response.headers() {
        if HOP.contains(&name.as_str()) {
            continue;
        }
        response_headers.insert(name.clone(), value.clone());
    }
    let bytes = match upstream_response.bytes().await {
        Ok(bytes) => bytes,
        Err(err) => return ApiError::Internal(err.to_string()).into_response(),
    };
    let mut response = Response::new(Body::from(bytes));
    *response.status_mut() = status;
    *response.headers_mut() = response_headers;
    response
}

fn blocked(method: &Method, path: &str) -> bool {
    let write = *method != Method::GET && *method != Method::HEAD && *method != Method::OPTIONS;
    if !write {
        return false;
    }
    path.starts_with("/api/inventory")
        || path.starts_with("/api/products")
        || path.starts_with("/api/categories")
}

fn upstream(state: &AppState, path_and_query: &str) -> Option<String> {
    let (path, query) = path_and_query
        .split_once('?')
        .map(|(path, query)| (path, Some(query)))
        .unwrap_or((path_and_query, None));
    let (base, rest) = if let Some(rest) = path.strip_prefix("/api/auth") {
        (state.auth_url.as_str(), rest)
    } else if path.starts_with("/api/products") || path.starts_with("/api/categories") {
        (state.catalog_url.as_str(), path.strip_prefix("/api").unwrap_or(path))
    } else if let Some(rest) = path.strip_prefix("/api/inventory") {
        (state.inventory_url.as_str(), rest)
    } else if path.starts_with("/api/cart") {
        (state.cart_url.as_str(), path.strip_prefix("/api").unwrap_or(path))
    } else if path.starts_with("/api/orders") {
        (state.order_url.as_str(), path.strip_prefix("/api").unwrap_or(path))
    } else {
        return None;
    };
    let rest = if rest.is_empty() { "/" } else { rest };
    let mut url = format!("{}{rest}", base.trim_end_matches('/'));
    if let Some(query) = query {
        url.push('?');
        url.push_str(query);
    }
    Some(url)
}

fn bearer(
    headers: &HeaderMap,
    secret: &str,
) -> Result<Option<common::jwt::Claims>, ApiError> {
    let Some(value) = headers.get("authorization").and_then(|v| v.to_str().ok()) else {
        return Ok(None);
    };
    let Some(token) = value.strip_prefix("Bearer ") else {
        return Err(ApiError::Unauthorized("invalid token".into()));
    };
    decode_token(token, secret).map(Some)
}

fn forward_headers(headers: &HeaderMap, claims: Option<&common::jwt::Claims>) -> HeaderMap {
    let mut out = HeaderMap::new();
    for (name, value) in headers {
        let lower = name.as_str();
        if HOP.contains(&lower) || lower == "x-user-id" || lower == "x-user-email" {
            continue;
        }
        out.insert(name.clone(), value.clone());
    }
    if let Some(claims) = claims {
        if let Ok(value) = HeaderValue::from_str(&claims.sub.to_string()) {
            out.insert(HeaderName::from_static("x-user-id"), value);
        }
        if let Ok(value) = HeaderValue::from_str(&claims.email) {
            out.insert(HeaderName::from_static("x-user-email"), value);
        }
    }
    out
}

fn client_ip(headers: &HeaderMap, addr: SocketAddr) -> String {
    headers
        .get("x-forwarded-for")
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.split(',').next())
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(|value| value.to_string())
        .unwrap_or_else(|| addr.ip().to_string())
}

async fn rate_limit(redis: &ConnectionManager, ip: &str) -> Result<(), ApiError> {
    let mut conn = redis.clone();
    let key = format!("rl:{ip}");
    let count: i64 = redis::cmd("INCR")
        .arg(&key)
        .query_async(&mut conn)
        .await
        .map_err(|err| ApiError::Internal(format!("rate limit: {err}")))?;
    let ttl: i64 = redis::cmd("TTL")
        .arg(&key)
        .query_async(&mut conn)
        .await
        .map_err(|err| ApiError::Internal(format!("rate limit: {err}")))?;
    if ttl < 0 {
        redis::cmd("EXPIRE")
            .arg(&key)
            .arg(60)
            .query_async::<()>(&mut conn)
            .await
            .map_err(|err| ApiError::Internal(format!("rate limit: {err}")))?;
    }
    if count > 100 {
        return Err(ApiError::TooManyRequests(
            "too many requests, try again in a minute".into(),
        ));
    }
    Ok(())
}
