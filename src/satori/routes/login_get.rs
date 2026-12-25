use axum::Json;

use crate::error::AppResult;
use crate::satori::login::get_login;
use crate::satori::types::Login;

pub async fn handler() -> AppResult<Json<Login>> {
    Ok(Json(get_login()))
}
