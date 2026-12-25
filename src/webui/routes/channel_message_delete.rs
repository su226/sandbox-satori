use axum::Json;
use axum::extract::State;
use presence_rs::Presence;
use serde::{Deserialize, Serialize};
use sqlx::Row;
use time::{OffsetDateTime, Timestamp};

use crate::AppState;
use crate::error::AppResult;
use crate::satori::login::{get_bot_user, get_login};
use crate::satori::types::{
    Channel,
    ChannelType,
    Event as SatoriEvent,
    Guild,
    Member,
    Message,
    User,
};
use crate::webui::events::Event as WebuiEvent;
use crate::webui::utils::{ensure_channel_message, ensure_member};

#[derive(Deserialize)]
pub struct ChannelMessageDeleteParams {
    guild_id: i64,
    channel_id: i64,
    operator_id: i64,
    message_id: i64,
}

#[derive(Serialize)]
pub struct ChannelMessageDeleteResult {}

pub async fn handler(
    State(state): State<AppState>,
    Json(params): Json<ChannelMessageDeleteParams>,
) -> AppResult<Json<ChannelMessageDeleteResult>> {
    let mut tx = state.pool.begin().await?;
    ensure_channel_message(
        &mut tx,
        params.guild_id,
        params.channel_id,
        params.message_id,
    )
    .await?;
    ensure_member(&mut tx, params.guild_id, params.operator_id).await?;
    sqlx::query("UPDATE channel_messages SET deleted = 1 WHERE channel_id = ? AND id = ?")
        .bind(params.channel_id)
        .bind(params.message_id)
        .execute(&mut *tx)
        .await?;
    let message = sqlx::query(
        r#"SELECT
            guilds.id AS guild_id,
            guilds.name AS guild_name,
            channels.name AS channel_name,
            channel_messages.content AS content,
            channel_messages.user_id AS user_id,
            channel_messages.created_at AS created_at,
            channel_messages.updated_at AS updated_at
        FROM channel_messages
        JOIN channels ON channel_messages.channel_id = channels.id
        JOIN guilds ON channels.guild_id = guilds.id
        WHERE channel_messages.channel_id = ? AND channel_messages.id = ?"#,
    )
    .bind(params.channel_id)
    .bind(params.message_id)
    .fetch_one(&mut *tx)
    .await?;
    let user_id: Option<i64> = message.get("user_id");
    let guild_id: i64 = message.get("guild_id");
    let guild_name: String = message.get("guild_name");
    let channel_name: String = message.get("channel_name");
    let content: String = message.get("content");
    let created_at: OffsetDateTime = message.get("created_at");
    let updated_at: Option<OffsetDateTime> = message.get("updated_at");
    let updated_at = updated_at.unwrap_or(created_at);
    let user = if let Some(user_id) = user_id {
        let user_name: String = sqlx::query_scalar("SELECT name FROM users WHERE id = ?")
            .bind(user_id)
            .fetch_one(&mut *tx)
            .await?;
        User {
            id: user_id.to_string(),
            name: Presence::Some(user_name.clone()),
            nick: Presence::Some(user_name),
            avatar: Presence::Null,
            is_bot: Presence::Some(false),
        }
    } else {
        get_bot_user()
    };
    let operator_name: String = sqlx::query_scalar("SELECT name FROM users WHERE id = ?")
        .bind(params.operator_id)
        .fetch_one(&mut *tx)
        .await?;
    tx.commit().await?;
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
    let member = Member {
        user: Presence::Some(user.clone()),
        nick: Presence::Null,
        avatar: Presence::Null,
        joined_at: Presence::Null,
        roles: Presence::Null,
    };
    state.bot_events.publish(SatoriEvent {
        sn: 0,
        event_type: "message-deleted".into(),
        timestamp: Timestamp::now(),
        login: get_login(),
        argv: Presence::Null,
        button: Presence::Null,
        channel: Presence::Some(channel.clone()),
        guild: Presence::Some(guild.clone()),
        member: Presence::Some(member.clone()),
        message: Presence::Some(Message {
            id: params.message_id.to_string(),
            content: Presence::Some(content),
            channel: Presence::Some(channel),
            guild: Presence::Some(guild),
            member: Presence::Some(member),
            user: Presence::Some(user.clone()),
            created_at: Presence::Some(created_at.into()),
            updated_at: Presence::Some(updated_at.into()),
        }),
        operator: Presence::Some(User {
            id: params.operator_id.to_string(),
            name: Presence::Some(operator_name.clone()),
            nick: Presence::Some(operator_name),
            avatar: Presence::Null,
            is_bot: Presence::Some(false),
        }),
        role: Presence::Null,
        user: Presence::Some(user),
        referrer: Presence::Null,
    });
    state
        .webui_events
        .publish(WebuiEvent::ChannelMessageDeleted {
            channel_id: params.channel_id,
            message_id: params.message_id,
        });
    Ok(Json(ChannelMessageDeleteResult {}))
}
