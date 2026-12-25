use axum::Json;
use axum::extract::State;
use presence_rs::Presence;
use serde::Deserialize;

use crate::AppState;
use crate::error::AppResult;
use crate::satori::types::{Channel, ChannelType};

#[derive(Deserialize)]
pub struct UserChannelCreateParams {
    user_id: String,
    #[allow(unused)]
    guild_id: Option<String>,
}

pub async fn handler(
    State(state): State<AppState>,
    Json(params): Json<UserChannelCreateParams>,
) -> AppResult<Json<Channel>> {
    let user_id: i64 = params.user_id.parse()?;
    let mut tx = state.pool.begin().await?;
    let name: String = sqlx::query_scalar("SELECT name FROM users WHERE id = ?")
        .bind(user_id)
        .fetch_one(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(Json(Channel {
        id: user_id.to_string(),
        channel_type: ChannelType::Direct,
        name: Presence::Some(name.clone()),
        parent_id: Presence::Null,
    }))
}
