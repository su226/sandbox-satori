use axum::Json;
use axum::extract::State;
use serde::{Deserialize, Serialize};
use sqlx::Row;
use sqlx::sqlite::SqliteRow;
use time::{OffsetDateTime, Timestamp};

use crate::AppState;
use crate::error::AppResult;
use crate::webui::types::{Cursor, Direction};
use crate::webui::utils::ensure_user;

#[derive(Deserialize)]
pub struct UserMessageListParams {
    user_id: i64,
    cursor: Option<Cursor>,
}

#[derive(Serialize)]
pub struct UserMessage {
    id: i64,
    outgoing: bool,
    content: String,
    #[serde(serialize_with = "crate::webui::utils::serialize_timestamp")]
    created_at: Timestamp,
    #[serde(serialize_with = "crate::webui::utils::serialize_timestamp")]
    updated_at: Timestamp,
    deleted: bool,
}

fn convert_user_message(row: SqliteRow) -> UserMessage {
    let created_at: OffsetDateTime = row.get("created_at");
    let updated_at: Option<OffsetDateTime> = row.get("updated_at");
    let updated_at = updated_at.unwrap_or(created_at);
    UserMessage {
        id: row.get("id"),
        outgoing: row.get("outgoing"),
        content: row.get("content"),
        created_at: created_at.into(),
        updated_at: updated_at.into(),
        deleted: row.get("deleted"),
    }
}

#[derive(Serialize)]
pub struct UserMessageListResult {
    messages: Vec<UserMessage>,
    has_more: bool,
}

pub async fn handler(
    State(state): State<AppState>,
    Json(params): Json<UserMessageListParams>,
) -> AppResult<Json<UserMessageListResult>> {
    let mut tx = state.pool.begin().await?;
    ensure_user(&mut tx, params.user_id).await?;
    let (messages, has_more) = if let Some(cursor) = params.cursor {
        match cursor.direction {
            Direction::Prev => {
                let mut messages: Vec<_> = sqlx::query(
                    r#"SELECT id, outgoing, content, created_at, updated_at, deleted
                    FROM user_messages
                    WHERE user_id = ? AND id < ?
                    ORDER BY id DESC
                    LIMIT 51"#,
                )
                .bind(params.user_id)
                .bind(cursor.id)
                .fetch_all(&mut *tx)
                .await?
                .into_iter()
                .map(convert_user_message)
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
                    r#"SELECT id, outgoing, content, created_at, updated_at, deleted
                    FROM user_messages
                    WHERE user_id = ? AND id > ?
                    ORDER BY id ASC
                    LIMIT 51"#,
                )
                .bind(params.user_id)
                .bind(cursor.id)
                .fetch_all(&mut *tx)
                .await?
                .into_iter()
                .map(convert_user_message)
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
            r#"SELECT id, outgoing, content, created_at, updated_at, deleted
            FROM user_messages
            WHERE user_id = ?
            ORDER BY id DESC
            LIMIT 50"#,
        )
        .bind(params.user_id)
        .fetch_all(&mut *tx)
        .await?
        .into_iter()
        .map(convert_user_message)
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
    Ok(Json(UserMessageListResult { messages, has_more }))
}
