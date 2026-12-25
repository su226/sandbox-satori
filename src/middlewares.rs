use axum::extract::{Request, State};
use axum::http::StatusCode;
use axum::http::header::AUTHORIZATION;
use axum::middleware::Next;
use axum::response::Response;
use constant_time_eq::constant_time_eq;

use crate::AppState;

pub async fn authorization(
    State(state): State<AppState>,
    request: Request,
    next: Next,
) -> Result<Response, StatusCode> {
    if let Some(token) = request.headers().get(AUTHORIZATION)
        && let Some(token) = token.as_bytes().strip_prefix(b"Bearer ")
        && constant_time_eq(token, state.settings.token.as_bytes())
    {
        Ok(next.run(request).await)
    } else {
        Err(StatusCode::UNAUTHORIZED)
    }
}

pub async fn satori_user_id(request: Request, next: Next) -> Result<Response, StatusCode> {
    if let Some(self_id) = request.headers().get("Satori-User-Id")
        && self_id == "0"
    {
        Ok(next.run(request).await)
    } else {
        Err(StatusCode::UNAUTHORIZED)
    }
}
