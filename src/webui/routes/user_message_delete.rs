use axum::Json;
use axum::extract::State;
use presence_rs::Presence;
use serde::{Deserialize, Serialize};
use sqlx::Row;
use time::{OffsetDateTime, Timestamp};

use crate::AppState;
use crate::error::AppResult;
use crate::satori::login::{get_bot_user, get_login};
use crate::satori::types::{Channel, ChannelType, Event as SatoriEvent, Message, User};
use crate::webui::events::Event as WebuiEvent;
use crate::webui::utils::ensure_user_message;

#[derive(Deserialize)]
pub struct UserMessageDeleteParams {
    user_id: i64,
    message_id: i64,
}

#[derive(Serialize)]
pub struct UserMessageDeleteResult {}

pub async fn handler(
    State(state): State<AppState>,
    Json(params): Json<UserMessageDeleteParams>,
) -> AppResult<Json<UserMessageDeleteResult>> {
    let mut tx = state.pool.begin().await?;
    ensure_user_message(&mut tx, params.user_id, params.message_id).await?;
    sqlx::query("UPDATE user_messages SET deleted = 1 WHERE user_id = ? AND id = ?")
        .bind(params.user_id)
        .bind(params.message_id)
        .execute(&mut *tx)
        .await?;
    let message = sqlx::query(
        r#"SELECT
            users.name AS user_name,
            user_messages.content AS content,
            user_messages.outgoing AS outgoing,
            user_messages.created_at AS created_at,
            user_messages.updated_at AS updated_at
        FROM user_messages
        JOIN users
        ON user_messages.user_id = users.id
        WHERE user_messages.user_id = ? AND user_messages.id = ?"#,
    )
    .bind(params.user_id)
    .bind(params.message_id)
    .fetch_one(&mut *tx)
    .await?;
    let user_name: String = message.get("user_name");
    let content: String = message.get("content");
    let outgoing: bool = message.get("outgoing");
    let created_at: OffsetDateTime = message.get("created_at");
    let updated_at: Option<OffsetDateTime> = message.get("updated_at");
    let updated_at = updated_at.unwrap_or(created_at);
    tx.commit().await?;
    let operator = User {
        id: params.user_id.to_string(),
        name: Presence::Some(user_name.clone()),
        nick: Presence::Some(user_name.clone()),
        avatar: Presence::Null,
        is_bot: Presence::Some(false),
    };
    let user = if outgoing {
        get_bot_user()
    } else {
        operator.clone()
    };
    let channel = Channel {
        id: params.user_id.to_string(),
        channel_type: ChannelType::Direct,
        name: Presence::Some(user_name),
        parent_id: Presence::Null,
    };
    state.bot_events.publish(SatoriEvent {
        sn: 0,
        event_type: "message-deleted".into(),
        timestamp: Timestamp::now(),
        login: get_login(),
        argv: Presence::Null,
        button: Presence::Null,
        channel: Presence::Some(channel.clone()),
        guild: Presence::Null,
        member: Presence::Null,
        message: Presence::Some(Message {
            id: params.message_id.to_string(),
            content: Presence::Some(content),
            channel: Presence::Some(channel),
            guild: Presence::Null,
            member: Presence::Null,
            user: Presence::Some(user.clone()),
            created_at: Presence::Some(created_at.into()),
            updated_at: Presence::Some(updated_at.into()),
        }),
        operator: Presence::Some(operator),
        role: Presence::Null,
        user: Presence::Some(user),
        referrer: Presence::Null,
    });
    state.webui_events.publish(WebuiEvent::UserMessageDeleted {
        user_id: params.user_id,
        message_id: params.message_id,
    });
    Ok(Json(UserMessageDeleteResult {}))
}
