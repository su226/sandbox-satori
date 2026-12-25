use axum::Json;
use axum::extract::State;
use presence_rs::Presence;
use serde::{Deserialize, Serialize};
use sqlx::Row;
use time::{OffsetDateTime, Timestamp};

use crate::AppState;
use crate::error::AppResult;
use crate::satori::element::parse;
use crate::satori::login::get_login;
use crate::satori::message::{
    MessageSanitizer,
    insert_channel_quote,
    insert_mention_names,
    render_messages,
    store_files,
};
use crate::satori::types::{
    Channel,
    ChannelType,
    Event as SatoriEvent,
    Guild,
    Member,
    Message as SatoriMessage,
    User,
};
use crate::webui::events::Event as WebuiEvent;
use crate::webui::utils::{ensure_channel, ensure_member};

#[derive(Deserialize)]
pub struct ChannelMessageCreateParams {
    guild_id: i64,
    channel_id: i64,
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
    Json(params): Json<ChannelMessageCreateParams>,
) -> AppResult<Json<Vec<SentMessage>>> {
    let mut tx = state.pool.begin().await?;
    ensure_channel(&mut tx, params.guild_id, params.channel_id).await?;
    ensure_member(&mut tx, params.guild_id, params.user_id).await?;
    let content = parse(&params.content);
    let mut content = MessageSanitizer::sanitize(&content);
    store_files(&mut content).await?;
    insert_mention_names(params.guild_id, &mut tx, &mut content).await?;
    insert_channel_quote(&mut tx, params.channel_id, &mut content).await?;
    let content = render_messages(&content);
    let mut messages = Vec::new();
    for message in content {
        let id = sqlx::query(
            "INSERT INTO channel_messages(channel_id, user_id, content) VALUES (?, ?, ?)",
        )
        .bind(params.channel_id)
        .bind(params.user_id)
        .bind(&message)
        .execute(&mut *tx)
        .await?
        .last_insert_rowid();
        let created_at: OffsetDateTime =
            sqlx::query_scalar("SELECT created_at FROM channel_messages WHERE id = ?")
                .bind(id)
                .fetch_one(&mut *tx)
                .await?;
        messages.push(SentMessage {
            id,
            content: message,
            created_at: created_at.into(),
        });
    }
    let guild_channel = sqlx::query(
        r#"SELECT guilds.id AS guild_id, guilds.name AS guild_name, channels.name AS channel_name
        FROM channels
        JOIN guilds
        ON channels.guild_id = guilds.id
        WHERE channels.id = ?"#,
    )
    .bind(params.channel_id)
    .fetch_one(&mut *tx)
    .await?;
    let guild_id = guild_channel.get("guild_id");
    let guild_name: String = guild_channel.get("guild_name");
    let channel_name: String = guild_channel.get("channel_name");
    let user_name: String = sqlx::query_scalar("SELECT name FROM users WHERE id = ?")
        .bind(params.user_id)
        .fetch_one(&mut *tx)
        .await?;
    tx.commit().await?;
    for message in &messages {
        state
            .webui_events
            .publish(WebuiEvent::ChannelMessageCreated {
                guild_id,
                channel_id: params.channel_id,
                user_id: params.user_id,
                user_name: user_name.clone(),
                message_id: message.id,
                channel_name: channel_name.clone(),
                content: message.content.clone(),
                timestamp: message.created_at,
            });
        let guild = Guild {
            id: guild_id.to_string(),
            name: Presence::Some(guild_name.clone()),
            avatar: Presence::Null,
        };
        let channel = Channel {
            id: (-params.channel_id).to_string(),
            channel_type: ChannelType::Text,
            name: Presence::Some(channel_name.clone()),
            parent_id: Presence::Null,
        };
        let user = User {
            id: params.user_id.to_string(),
            name: Presence::Some(user_name.clone()),
            nick: Presence::Some(user_name.clone()),
            avatar: Presence::Null,
            is_bot: Presence::Some(false),
        };
        let member = Member {
            user: Presence::Some(user.clone()),
            nick: Presence::Null,
            avatar: Presence::Null,
            joined_at: Presence::Null,
            roles: Presence::Null,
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
            guild: Presence::Some(guild.clone()),
            member: Presence::Some(member.clone()),
            message: Presence::Some(SatoriMessage {
                id: message.id.to_string(),
                content: Presence::Some(message.content.clone()),
                channel: Presence::Some(channel),
                guild: Presence::Some(guild),
                member: Presence::Some(member),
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
