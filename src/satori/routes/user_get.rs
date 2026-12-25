use axum::Json;
use axum::extract::State;
use presence_rs::Presence;
use serde::Deserialize;

use crate::AppState;
use crate::error::AppResult;
use crate::satori::login::get_bot_user;
use crate::satori::types::User;

#[derive(Deserialize)]
pub struct UserGetParams {
    user_id: String,
}

pub async fn handler(
    State(state): State<AppState>,
    Json(params): Json<UserGetParams>,
) -> AppResult<Json<User>> {
    let user_id: i64 = params.user_id.parse()?;
    if user_id == 0 {
        return Ok(Json(get_bot_user()));
    }
    let mut tx = state.pool.begin().await?;
    let name: String = sqlx::query_scalar("SELECT name FROM users WHERE id = ?")
        .bind(user_id)
        .fetch_one(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(Json(User {
        id: user_id.to_string(),
        name: Presence::Some(name.clone()),
        nick: Presence::Some(name),
        avatar: Presence::Null,
        is_bot: Presence::Some(false),
    }))
}
