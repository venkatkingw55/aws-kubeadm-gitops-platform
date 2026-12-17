use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde::Serialize;

#[derive(Debug, thiserror::Error)]
pub enum ApiError {
    #[error("{0}")]
    NotFound(String),
    #[error("{0}")]
    Unauthorized(String),
    #[error("{0}")]
    Conflict(String),
    #[error("{0}")]
    Validation(String),
    #[error("{0}")]
    TooManyRequests(String),
    #[error("{0}")]
    Internal(String),
}

#[derive(Serialize)]
struct ErrorBody<'a> {
    error: ErrorInner<'a>,
}

#[derive(Serialize)]
struct ErrorInner<'a> {
    code: &'a str,
    message: String,
}

impl ApiError {
    fn code_status(&self) -> (&'static str, StatusCode) {
        match self {
            ApiError::NotFound(_) => ("not_found", StatusCode::NOT_FOUND),
            ApiError::Unauthorized(_) => ("unauthorized", StatusCode::UNAUTHORIZED),
            ApiError::Conflict(_) => ("conflict", StatusCode::CONFLICT),
            ApiError::Validation(_) => ("validation", StatusCode::BAD_REQUEST),
            ApiError::TooManyRequests(_) => ("rate_limited", StatusCode::TOO_MANY_REQUESTS),
            ApiError::Internal(_) => ("internal", StatusCode::INTERNAL_SERVER_ERROR),
        }
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let (code, status) = self.code_status();
        let message = self.to_string();
        let body = ErrorBody {
            error: ErrorInner { code, message },
        };
        (status, Json(body)).into_response()
    }
}

#[cfg(test)]
mod tests {
    use super::ApiError;
    use axum::response::IntoResponse;

    #[test]
    fn errors_use_the_status_the_client_branches_on() {
        assert_eq!(
            ApiError::Validation("bad".into()).into_response().status(),
            axum::http::StatusCode::BAD_REQUEST
        );
        assert_eq!(
            ApiError::Unauthorized("no".into()).into_response().status(),
            axum::http::StatusCode::UNAUTHORIZED
        );
        assert_eq!(
            ApiError::TooManyRequests("slow".into())
                .into_response()
                .status(),
            axum::http::StatusCode::TOO_MANY_REQUESTS
        );
        assert_eq!(
            ApiError::Conflict("taken".into()).into_response().status(),
            axum::http::StatusCode::CONFLICT
        );
    }
}
