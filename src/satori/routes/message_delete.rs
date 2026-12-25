use axum::Json;
use axum::extract::State;
use serde::{Deserialize, Serialize};

use crate::AppState;
use crate::error::AppResult;
use crate::webui::events::Event as WebuiEvent;

#[derive(Deserialize)]
pub struct MessageDeleteParams {
    channel_id: String,
    message_id: String,
}

#[derive(Serialize)]
pub struct MessageDeleteResult {}

pub async fn handler(
    State(state): State<AppState>,
    Json(params): Json<MessageDeleteParams>,
) -> AppResult<Json<MessageDeleteResult>> {
    let channel_id: i64 = params.channel_id.parse()?;
    let message_id: i64 = params.message_id.parse()?;
    let mut tx = state.pool.begin().await?;
    if channel_id < 0 {
        sqlx::query("UPDATE channel_messages SET deleted = 1 WHERE channel_id = ? AND id = ?")
            .bind(-channel_id)
            .bind(message_id)
            .execute(&mut *tx)
            .await?;
        state
            .webui_events
            .publish(WebuiEvent::ChannelMessageDeleted {
                channel_id: -channel_id,
                message_id,
            });
    } else {
        sqlx::query("UPDATE user_messages SET deleted = 1 WHERE user_id = ? AND id = ?")
            .bind(channel_id)
            .bind(message_id)
            .execute(&mut *tx)
            .await?;
        state.webui_events.publish(WebuiEvent::UserMessageDeleted {
            user_id: channel_id,
            message_id,
        });
    }
    tx.commit().await?;
    Ok(Json(MessageDeleteResult {}))
}
