use axum::Json;
use axum::extract::State;
use presence_rs::Presence;
use serde::{Deserialize, Serialize};
use time::{OffsetDateTime, Timestamp};

use crate::AppState;
use crate::error::AppResult;
use crate::satori::element::parse;
use crate::satori::login::get_login;
use crate::satori::message::{
    MessageSanitizer,
    insert_user_quote,
    reject_mentions,
    render_messages,
    store_files,
};
use crate::satori::types::{
    Channel,
    ChannelType,
    Event as SatoriEvent,
    Message as SatoriMessage,
    User,
};
use crate::webui::events::Event as WebuiEvent;
use crate::webui::utils::ensure_user;

#[derive(Deserialize)]
pub struct UserMessageCreateParams {
    user_id: i64,
    content: String,
}

#[derive(Serialize)]
pub struct SentMessage {
    id: i64,
    content: String,
    #[serde(serialize_with = "crate::webui::utils::serialize_timestamp")]
    created_at: Timestamp,
}

pub async fn handler(
    State(state): State<AppState>,
    Json(params): Json<UserMessageCreateParams>,
) -> AppResult<Json<Vec<SentMessage>>> {
    let mut tx = state.pool.begin().await?;
    ensure_user(&mut tx, params.user_id).await?;
    let content = parse(&params.content);
    let mut content = MessageSanitizer::sanitize(&content);
    store_files(&mut content).await?;
    reject_mentions(&content)?;
    insert_user_quote(&mut tx, params.user_id, &mut content).await?;
    let content = render_messages(&content);
    let mut messages = Vec::new();
    for message in content {
        let id =
            sqlx::query("INSERT INTO user_messages(user_id, outgoing, content) VALUES (?, 0, ?)")
                .bind(params.user_id)
                .bind(&message)
                .execute(&mut *tx)
                .await?
                .last_insert_rowid();
        let created_at: OffsetDateTime =
            sqlx::query_scalar("SELECT created_at FROM user_messages WHERE id = ?")
                .bind(id)
                .fetch_one(&mut *tx)
                .await?;
        messages.push(SentMessage {
            id,
            content: message,
            created_at: created_at.into(),
        });
    }
    let user_name: String = sqlx::query_scalar("SELECT name FROM users WHERE id = ?")
        .bind(params.user_id)
        .fetch_one(&mut *tx)
        .await?;
    tx.commit().await?;
    for message in &messages {
        state.webui_events.publish(WebuiEvent::UserMessageCreated {
            user_id: params.user_id,
            outgoing: false,
            message_id: message.id,
            content: message.content.clone(),
            timestamp: message.created_at,
        });
        let channel = Channel {
            id: params.user_id.to_string(),
            channel_type: ChannelType::Direct,
            name: Presence::Some(user_name.clone()),
            parent_id: Presence::Null,
        };
        let user = User {
            id: params.user_id.to_string(),
            name: Presence::Some(user_name.clone()),
            nick: Presence::Some(user_name.clone()),
            avatar: Presence::Null,
            is_bot: Presence::Some(false),
        };
        let event_type = if message.content.starts_with("/") {
            "interaction/command"
        } else {
            "message-created"
        };
        state.bot_events.publish(SatoriEvent {
            sn: 0,
            event_type: event_type.into(),
            timestamp: message.created_at,
            login: get_login(),
            argv: Presence::Null,
            button: Presence::Null,
            channel: Presence::Some(channel.clone()),
            guild: Presence::Null,
            member: Presence::Null,
            message: Presence::Some(SatoriMessage {
                id: message.id.to_string(),
                content: Presence::Some(message.content.clone()),
                channel: Presence::Some(channel),
                guild: Presence::Null,
                member: Presence::Null,
                user: Presence::Some(user.clone()),
                created_at: Presence::Some(message.created_at),
                updated_at: Presence::Null,
            }),
            operator: Presence::Null,
            role: Presence::Null,
            user: Presence::Some(user),
            referrer: Presence::Null,
        });
    }
    Ok(Json(messages))
}
