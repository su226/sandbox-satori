use axum::Json;
use axum::extract::State;
use serde::{Deserialize, Serialize};
use sqlx::Row;

use crate::AppState;
use crate::error::AppResult;
use crate::webui::utils::ensure_guild;

#[derive(Deserialize)]
pub struct ChannelListParams {
    guild_id: i64,
}

#[derive(Serialize)]
pub struct Channel {
    id: i64,
    name: String,
}

pub async fn handler(
    State(state): State<AppState>,
    Json(params): Json<ChannelListParams>,
) -> AppResult<Json<Vec<Channel>>> {
    let mut tx = state.pool.begin().await?;
    ensure_guild(&mut tx, params.guild_id).await?;
    let channels = sqlx::query("SELECT id, name FROM channels WHERE guild_id = ? AND deleted = 0")
        .bind(params.guild_id)
        .fetch_all(&mut *tx)
        .await?
        .into_iter()
        .map(|x| Channel {
            id: x.get("id"),
            name: x.get("name"),
        })
        .collect();
    tx.commit().await?;
    Ok(Json(channels))
}
