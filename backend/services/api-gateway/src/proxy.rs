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
    route_upstream(
        &state.auth_url,
        &state.catalog_url,
        &state.inventory_url,
        &state.cart_url,
        &state.order_url,
        path_and_query,
    )
}

fn route_upstream(
    auth_url: &str,
    catalog_url: &str,
    inventory_url: &str,
    cart_url: &str,
    order_url: &str,
    path_and_query: &str,
) -> Option<String> {
    let (path, query) = path_and_query
        .split_once('?')
        .map(|(path, query)| (path, Some(query)))
        .unwrap_or((path_and_query, None));
    let (base, rest) = if let Some(rest) = path.strip_prefix("/api/auth") {
        (auth_url, rest)
    } else if path.starts_with("/api/products") || path.starts_with("/api/categories") {
        (catalog_url, path.strip_prefix("/api").unwrap_or(path))
    } else if let Some(rest) = path.strip_prefix("/api/inventory") {
        (inventory_url, rest)
    } else if path.starts_with("/api/cart") {
        (cart_url, path.strip_prefix("/api").unwrap_or(path))
    } else if path.starts_with("/api/orders") {
        (order_url, path.strip_prefix("/api").unwrap_or(path))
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
    if over_limit(count) {
        return Err(ApiError::TooManyRequests(
            "too many requests, try again in a minute".into(),
        ));
    }
    Ok(())
}

fn over_limit(count: i64) -> bool {
    count > 100
}

#[cfg(test)]
mod tests {
    use super::{bearer, blocked, client_ip, forward_headers, over_limit, route_upstream};
    use axum::http::{HeaderMap, HeaderValue, Method};
    use common::jwt::{encode_token, ACCESS_TTL};
    use std::net::SocketAddr;
    use uuid::Uuid;

    fn urls(path: &str) -> Option<String> {
        route_upstream(
            "http://auth:8081",
            "http://catalog:8082",
            "http://inventory:8083",
            "http://cart:8084",
            "http://orders:8085",
            path,
        )
    }

    #[test]
    fn public_writes_to_catalog_and_inventory_are_blocked() {
        assert!(blocked(&Method::POST, "/api/products"));
        assert!(blocked(&Method::POST, "/api/inventory/reserve"));
        assert!(blocked(&Method::DELETE, "/api/categories/mugs"));
        assert!(!blocked(&Method::GET, "/api/products"));
        assert!(!blocked(&Method::POST, "/api/orders"));
        assert!(!blocked(&Method::POST, "/api/cart"));
    }

    #[test]
    fn routes_keep_the_upstream_path_and_query() {
        assert_eq!(
            urls("/api/auth/login"),
            Some("http://auth:8081/login".into())
        );
        assert_eq!(
            urls("/api/products?q=mug"),
            Some("http://catalog:8082/products?q=mug".into())
        );
        assert_eq!(
            urls("/api/orders/abc"),
            Some("http://orders:8085/orders/abc".into())
        );
        assert_eq!(urls("/api/payments"), None);
    }

    #[test]
    fn client_identity_headers_come_from_the_token() {
        let user_id = Uuid::new_v4();
        let token = encode_token(user_id, "ada@shop.test", "secret", ACCESS_TTL).unwrap();
        let mut headers = HeaderMap::new();
        headers.insert(
            "authorization",
            HeaderValue::from_str(&format!("Bearer {token}")).unwrap(),
        );
        headers.insert("x-user-id", HeaderValue::from_static("forged"));
        headers.insert("x-user-email", HeaderValue::from_static("forged@shop.test"));
        let claims = bearer(&headers, "secret").unwrap().unwrap();
        let forwarded = forward_headers(&headers, Some(&claims));
        assert_eq!(
            forwarded.get("x-user-id").unwrap(),
            user_id.to_string().as_str()
        );
        assert_eq!(forwarded.get("x-user-email").unwrap(), "ada@shop.test");
        assert!(bearer(&headers, "wrong-secret").is_err());
    }

    #[test]
    fn client_ip_uses_the_first_forwarded_address() {
        let mut headers = HeaderMap::new();
        headers.insert(
            "x-forwarded-for",
            HeaderValue::from_static("203.0.113.5, 10.0.0.8"),
        );
        let addr: SocketAddr = "10.0.0.8:40000".parse().unwrap();
        assert_eq!(client_ip(&headers, addr), "203.0.113.5");
        assert_eq!(client_ip(&HeaderMap::new(), addr), "10.0.0.8");
    }

    #[test]
    fn the_hundredth_request_is_allowed() {
        assert!(!over_limit(100));
        assert!(over_limit(101));
    }
}
