use axum::Json;
use axum::extract::State;
use serde::{Deserialize, Serialize};
use sqlx::Row;
use sqlx::sqlite::SqliteRow;
use time::{OffsetDateTime, Timestamp};

use crate::AppState;
use crate::error::AppResult;
use crate::webui::types::{Cursor, Direction};
use crate::webui::utils::ensure_channel;

#[derive(Deserialize)]
pub struct ChannelMessageListParams {
    guild_id: i64,
    channel_id: i64,
    cursor: Option<Cursor>,
}

#[derive(Serialize)]
pub struct ChannelMessage {
    id: i64,
    user_id: i64,
    user_name: String,
    content: String,
    #[serde(serialize_with = "crate::webui::utils::serialize_timestamp")]
    created_at: Timestamp,
    #[serde(serialize_with = "crate::webui::utils::serialize_timestamp")]
    updated_at: Timestamp,
    deleted: bool,
}

fn convert_channel_message(row: SqliteRow) -> ChannelMessage {
    let user_id: Option<i64> = row.get("user_id");
    let user_name: Option<String> = row.get("user_name");
    let created_at: OffsetDateTime = row.get("created_at");
    let updated_at: Option<OffsetDateTime> = row.get("updated_at");
    let updated_at = updated_at.unwrap_or(created_at);
    ChannelMessage {
        id: row.get("id"),
        user_id: user_id.unwrap_or(0),
        user_name: user_name.unwrap_or_default(),
        content: row.get("content"),
        created_at: created_at.into(),
        updated_at: updated_at.into(),
        deleted: row.get("deleted"),
    }
}

#[derive(Serialize)]
pub struct ChannelMessageListResult {
    messages: Vec<ChannelMessage>,
    has_more: bool,
}

pub async fn handler(
    State(state): State<AppState>,
    Json(params): Json<ChannelMessageListParams>,
) -> AppResult<Json<ChannelMessageListResult>> {
    let mut tx = state.pool.begin().await?;
    ensure_channel(&mut tx, params.guild_id, params.channel_id).await?;
    let (messages, has_more) = if let Some(cursor) = params.cursor {
        match cursor.direction {
            Direction::Prev => {
                let mut messages: Vec<_> = sqlx::query(
                    r#"
                    SELECT
                        channel_messages.id AS id,
                        channel_messages.user_id AS user_id,
                        users.name AS user_name,
                        channel_messages.content AS content,
                        channel_messages.created_at AS created_at,
                        channel_messages.updated_at AS updated_at,
                        channel_messages.deleted AS deleted
                    FROM channel_messages
                    LEFT JOIN users
                    ON channel_messages.user_id = users.id
                    WHERE channel_messages.channel_id = ? AND channel_messages.id < ?
                    ORDER BY id DESC
                    LIMIT 51
                    "#,
                )
                .bind(params.channel_id)
                .bind(cursor.id)
                .fetch_all(&mut *tx)
                .await?
                .into_iter()
                .map(convert_channel_message)
                .collect();
                if messages.len() > 50 {
                    messages.pop();
                    messages.reverse();
                    (messages, true)
                } else {
                    messages.reverse();
                    (messages, false)
                }
            }
            Direction::Next => {
                let mut messages: Vec<_> = sqlx::query(
                    r#"
                    SELECT
                        channel_messages.id AS id,
                        channel_messages.user_id AS user_id,
                        users.name AS user_name,
                        channel_messages.content AS content,
                        channel_messages.created_at AS created_at,
                        channel_messages.updated_at AS updated_at,
                        channel_messages.deleted AS deleted
                    FROM channel_messages
                    LEFT JOIN users
                    ON channel_messages.user_id = users.id
                    WHERE channel_messages.channel_id = ? AND channel_messages.id > ?
                    ORDER BY id ASC
                    LIMIT 51
                    "#,
                )
                .bind(params.channel_id)
                .bind(cursor.id)
                .fetch_all(&mut *tx)
                .await?
                .into_iter()
                .map(convert_channel_message)
                .collect();
                if messages.len() > 50 {
                    messages.pop();
                    (messages, true)
                } else {
                    (messages, false)
                }
            }
        }
    } else {
        let mut messages: Vec<_> = sqlx::query(
            r#"
            SELECT
                channel_messages.id AS id,
                channel_messages.user_id AS user_id,
                users.name AS user_name,
                channel_messages.content AS content,
                channel_messages.created_at AS created_at,
                channel_messages.updated_at AS updated_at,
                channel_messages.deleted AS deleted
            FROM channel_messages
            LEFT JOIN users
            ON channel_messages.user_id = users.id
            WHERE channel_messages.channel_id = ?
            ORDER BY id DESC
            LIMIT 51
            "#,
        )
        .bind(params.channel_id)
        .fetch_all(&mut *tx)
        .await?
        .into_iter()
        .map(convert_channel_message)
        .collect();
        if messages.len() > 50 {
            messages.pop();
            messages.reverse();
            (messages, true)
        } else {
            messages.reverse();
            (messages, false)
        }
    };
    tx.commit().await?;
    Ok(Json(ChannelMessageListResult { messages, has_more }))
}
