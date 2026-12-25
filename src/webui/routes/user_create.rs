use axum::Json;
use axum::extract::State;
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;

use crate::AppState;
use crate::error::AppResult;
use crate::webui::events::Event;

#[derive(Deserialize)]
pub struct UserCreateParams {
    name: String,
}

#[derive(Serialize)]
pub struct UserCreateResult {
    id: i64,
}

pub async fn handler(
    State(state): State<AppState>,
    Json(params): Json<UserCreateParams>,
) -> AppResult<Json<UserCreateResult>> {
    let mut tx = state.pool.begin().await?;
    let id = sqlx::query("INSERT INTO users(name) VALUES (?)")
        .bind(&params.name)
        .execute(&mut *tx)
        .await?
        .last_insert_rowid();
    let created_at: OffsetDateTime =
        sqlx::query_scalar("SELECT created_at FROM users WHERE id = ?")
            .bind(id)
            .fetch_one(&mut *tx)
            .await?;
    tx.commit().await?;
    state.webui_events.publish(Event::UserCreated {
        user_id: id,
        name: params.name,
        timestamp: created_at.into(),
    });
    Ok(Json(UserCreateResult { id }))
}
