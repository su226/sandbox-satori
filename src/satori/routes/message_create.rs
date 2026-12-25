use axum::Json;
use axum::extract::State;
use presence_rs::Presence;
use reqwest::StatusCode;
use serde::Deserialize;
use sqlx::Row;
use time::OffsetDateTime;

use crate::error::AppResult;
use crate::satori::element::parse;
use crate::satori::login::get_bot_user;
use crate::satori::message::{
    MessageSanitizer,
    insert_channel_quote,
    insert_mention_names,
    insert_user_quote,
    reject_mentions,
    render_messages,
    store_files,
};
use crate::satori::types::{Channel, ChannelType, Guild, Member, Message as SatoriMessage};
use crate::webui::events::Event as WebuiEvent;
use crate::{AppState, app_bail};

#[derive(Deserialize)]
pub struct MessageCreateParams {
    channel_id: String,
    content: String,
}

struct SentMessage {
    id: i64,
    content: String,
    created_at: OffsetDateTime,
}

async fn channel_message_create(
    state: &AppState,
    channel_id: i64,
    content: &str,
) -> anyhow::Result<Vec<SatoriMessage>> {
    let mut tx = state.pool.begin().await?;
    let guild_channel = sqlx::query(
        r#"SELECT guilds.id AS guild_id, guilds.name AS guild_name, channels.name AS channel_name
        FROM channels
        JOIN guilds
        ON channels.guild_id = guilds.id
        WHERE channels.id = ?"#,
    )
    .bind(channel_id)
    .fetch_one(&mut *tx)
    .await?;
    let guild_id = guild_channel.get("guild_id");
    let guild_name: String = guild_channel.get("guild_name");
    let channel_name: String = guild_channel.get("channel_name");
    let content = parse(content);
    let mut content = MessageSanitizer::sanitize(&content);
    store_files(&mut content).await?;
    insert_mention_names(guild_id, &mut tx, &mut content).await?;
    insert_channel_quote(&mut tx, channel_id, &mut content).await?;
    let content = render_messages(&content);
    let mut messages = Vec::new();
    for message in content {
        let id = sqlx::query("INSERT INTO channel_messages(channel_id, content) VALUES (?, ?)")
            .bind(channel_id)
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
            created_at,
        });
    }
    tx.commit().await?;
    let mut satori_messages = Vec::new();
    for message in &messages {
        state
            .webui_events
            .publish(WebuiEvent::ChannelMessageCreated {
                guild_id,
                channel_id,
                user_id: 0,
                user_name: String::new(),
                message_id: message.id,
                channel_name: channel_name.clone(),
                content: message.content.clone(),
                timestamp: message.created_at.into(),
            });
        let guild = Guild {
            id: guild_id.to_string(),
            name: Presence::Some(guild_name.clone()),
            avatar: Presence::Null,
        };
        let channel = Channel {
            id: (-channel_id).to_string(),
            channel_type: ChannelType::Text,
            name: Presence::Some(channel_name.clone()),
            parent_id: Presence::Null,
        };
        let user = get_bot_user();
        let member = Member {
            user: Presence::Some(user.clone()),
            nick: Presence::Null,
            avatar: Presence::Null,
            joined_at: Presence::Null,
            roles: Presence::Null,
        };
        satori_messages.push(SatoriMessage {
            id: message.id.to_string(),
            content: Presence::Some(message.content.clone()),
            channel: Presence::Some(channel.clone()),
            guild: Presence::Some(guild.clone()),
            member: Presence::Some(member.clone()),
            user: Presence::Some(user.clone()),
            created_at: Presence::Some(message.created_at.into()),
            updated_at: Presence::Null,
        });
    }
    Ok(satori_messages)
}

async fn user_message_create(
    state: &AppState,
    user_id: i64,
    content: &str,
) -> anyhow::Result<Vec<SatoriMessage>> {
    let mut tx = state.pool.begin().await?;
    let content = parse(content);
    let mut content = MessageSanitizer::sanitize(&content);
    store_files(&mut content).await?;
    reject_mentions(&content)?;
    insert_user_quote(&mut tx, user_id, &mut content).await?;
    let content = render_messages(&content);
    let mut messages = Vec::new();
    for message in content {
        let id =
            sqlx::query("INSERT INTO user_messages(user_id, outgoing, content) VALUES (?, 1, ?)")
                .bind(user_id)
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
            created_at,
        });
    }
    let user_name: String = sqlx::query_scalar("SELECT name FROM users WHERE id = ?")
        .bind(user_id)
        .fetch_one(&mut *tx)
        .await?;
    tx.commit().await?;
    let mut satori_messages = Vec::new();
    for message in &messages {
        state.webui_events.publish(WebuiEvent::UserMessageCreated {
            user_id,
            outgoing: true,
            message_id: message.id,
            content: message.content.clone(),
            timestamp: message.created_at.into(),
        });
        let channel = Channel {
            id: user_id.to_string(),
            channel_type: ChannelType::Direct,
            name: Presence::Some(user_name.clone()),
            parent_id: Presence::Null,
        };
        satori_messages.push(SatoriMessage {
            id: message.id.to_string(),
            content: Presence::Some(message.content.clone()),
            channel: Presence::Some(channel.clone()),
            guild: Presence::Null,
            member: Presence::Null,
            user: Presence::Some(get_bot_user()),
            created_at: Presence::Some(message.created_at.into()),
            updated_at: Presence::Null,
        });
    }
    Ok(satori_messages)
}

pub async fn handler(
    State(state): State<AppState>,
    Json(params): Json<MessageCreateParams>,
) -> AppResult<Json<Vec<SatoriMessage>>> {
    let channel_id: i64 = params.channel_id.parse()?;
    let messages = if channel_id < 0 {
        channel_message_create(&state, -channel_id, &params.content).await?
    } else if channel_id > 0 {
        user_message_create(&state, channel_id, &params.content).await?
    } else {
        app_bail!(
            StatusCode::BAD_REQUEST,
            "SEND_TO_SELF",
            "无法向机器人自身发送消息"
        );
    };
    Ok(Json(messages))
}
