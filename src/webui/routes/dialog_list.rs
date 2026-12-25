use axum::Json;
use axum::extract::State;
use serde::Serialize;
use sqlx::Row;
use time::{OffsetDateTime, Timestamp};

use crate::AppState;
use crate::error::AppResult;

#[derive(Serialize)]
pub struct GuildPreview {
    channel_name: String,
    message: String,
}

#[derive(Serialize)]
#[serde(tag = "type")]
pub enum Dialog {
    #[serde(rename = "user")]
    User {
        id: i64,
        name: String,
        preview: Option<String>,
        #[serde(serialize_with = "crate::webui::utils::serialize_timestamp")]
        timestamp: Timestamp,
    },
    #[serde(rename = "guild")]
    Guild {
        id: i64,
        name: String,
        preview: Option<GuildPreview>,
        #[serde(serialize_with = "crate::webui::utils::serialize_timestamp")]
        timestamp: Timestamp,
    },
}

pub async fn handler(State(state): State<AppState>) -> AppResult<Json<Vec<Dialog>>> {
    let mut tx = state.pool.begin().await?;
    let mut dialogs = Vec::new();
    let users = sqlx::query("SELECT id, name, created_at FROM users WHERE deleted = 0")
        .fetch_all(&mut *tx)
        .await?;
    for user in users {
        let user_id = user.get("id");
        let message = sqlx::query(
            r#"SELECT content, created_at
            FROM user_messages
            WHERE user_id = ?
            ORDER BY created_at DESC
            LIMIT 1"#,
        )
        .bind(user_id)
        .fetch_optional(&mut *tx)
        .await?;
        let (preview, timestamp) = if let Some(message) = message {
            let created_at: OffsetDateTime = message.get("created_at");
            (Some(message.get("content")), created_at.into())
        } else {
            let created_at: OffsetDateTime = user.get("created_at");
            (None, created_at.into())
        };
        dialogs.push(Dialog::User {
            id: user_id,
            name: user.get("name"),
            preview,
            timestamp,
        });
    }
    let guilds = sqlx::query("SELECT id, name, created_at FROM guilds WHERE deleted = 0")
        .fetch_all(&mut *tx)
        .await?;
    for guild in guilds {
        let guild_id = guild.get("id");
        let message = sqlx::query(
            r#"SELECT channels.name AS channel_name, channel_messages.content AS content, channel_messages.created_at AS created_at
            FROM channel_messages
            JOIN channels
            ON channel_messages.channel_id = channels.id
            WHERE channels.guild_id = ?
            ORDER BY channel_messages.created_at DESC
            LIMIT 1"#,
        )
        .bind(guild_id)
        .fetch_optional(&mut *tx)
        .await?;
        let (preview, timestamp) = if let Some(message) = message {
            let preview = GuildPreview {
                channel_name: message.get("channel_name"),
                message: message.get("content"),
            };
            let created_at: OffsetDateTime = message.get("created_at");
            (Some(preview), created_at.into())
        } else {
            let timestamp: OffsetDateTime = guild.get("created_at");
            (None, timestamp.into())
        };
        dialogs.push(Dialog::Guild {
            id: guild_id,
            name: guild.get("name"),
            preview,
            timestamp,
        });
    }
    tx.commit().await?;
    Ok(Json(dialogs))
}
