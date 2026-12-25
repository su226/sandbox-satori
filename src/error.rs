use axum::Json;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use serde::Serialize;

#[derive(Serialize)]
pub struct ErrorDetail {
    pub code: String,
    pub message: String,
}

pub struct AppError {
    http_code: StatusCode,
    code: String,
    message: String,
}

impl AppError {
    pub fn new(http_code: StatusCode, code: impl ToString, description: impl ToString) -> Self {
        Self {
            http_code,
            code: code.to_string(),
            message: description.to_string(),
        }
    }
}

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        let detail = ErrorDetail {
            code: self.code,
            message: self.message,
        };
        (self.http_code, Json(detail)).into_response()
    }
}

impl<E> From<E> for AppError
where
    E: Into<anyhow::Error>,
{
    fn from(err: E) -> Self {
        AppError::new(StatusCode::INTERNAL_SERVER_ERROR, "OTHER_ERROR", err.into())
    }
}

pub type AppResult<T> = Result<T, AppError>;

#[macro_export]
macro_rules! app_bail {
    ($http_code:expr, $code:expr, $($arg:tt)*) => {
        return Err($crate::error::AppError::new($http_code, $code, format!($($arg)*)));
    };
}
