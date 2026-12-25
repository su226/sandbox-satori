use axum::Json;
use axum::extract::State;
use serde::{Deserialize, Serialize};
use sqlx::Row;

use crate::AppState;
use crate::error::AppResult;
use crate::webui::utils::ensure_guild;

#[derive(Deserialize)]
pub struct MemberListParams {
    guild_id: i64,
}

#[derive(Serialize)]
pub struct Member {
    id: i64,
    name: String,
}

pub async fn handler(
    State(state): State<AppState>,
    Json(params): Json<MemberListParams>,
) -> AppResult<Json<Vec<Member>>> {
    let mut tx = state.pool.begin().await?;
    ensure_guild(&mut tx, params.guild_id).await?;
    let members = sqlx::query("SELECT users.id, users.name FROM members JOIN users ON members.user_id = users.id WHERE members.guild_id = ?")
        .bind(params.guild_id)
        .fetch_all(&mut *tx)
        .await?
        .into_iter()
        .map(|x| Member { id: x.get("id"), name: x.get("name") })
        .collect();
    tx.commit().await?;
    Ok(Json(members))
}
