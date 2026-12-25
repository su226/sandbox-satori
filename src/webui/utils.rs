use reqwest::StatusCode;
use serde::Serializer;
use sqlx::{Row, SqliteConnection};
use time::Timestamp;
use time::format_description::well_known::Iso8601;

use crate::app_bail;
use crate::error::AppResult;

pub fn serialize_timestamp<S: Serializer>(
    value: &Timestamp,
    serializer: S,
) -> Result<S::Ok, S::Error> {
    serializer.serialize_str(&value.to_utc().format(&Iso8601::DEFAULT).unwrap())
}

pub async fn ensure_user(tx: &mut SqliteConnection, user_id: i64) -> AppResult<()> {
    let Some(deleted) = sqlx::query(
        r#"SELECT deleted
        FROM users
        WHERE id = ?"#,
    )
    .bind(user_id)
    .fetch_optional(tx)
    .await?
    else {
        app_bail!(StatusCode::NOT_FOUND, "USER_NOT_FOUND", "未找到用户");
    };
    if deleted.get("deleted") {
        app_bail!(StatusCode::NOT_FOUND, "USER_NOT_FOUND", "未找到用户");
    }
    Ok(())
}

pub async fn ensure_user_message(
    tx: &mut SqliteConnection,
    user_id: i64,
    message_id: i64,
) -> AppResult<()> {
    ensure_user(tx, user_id).await?;
    let Some(deleted) = sqlx::query(
        r#"SELECT deleted
        FROM user_messages
        WHERE id = ? AND user_id = ?"#,
    )
    .bind(message_id)
    .bind(user_id)
    .fetch_optional(tx)
    .await?
    else {
        app_bail!(StatusCode::NOT_FOUND, "MESSAGE_NOT_FOUND", "未找到消息");
    };
    if deleted.get("deleted") {
        app_bail!(StatusCode::NOT_FOUND, "MESSAGE_NOT_FOUND", "未找到消息");
    }
    Ok(())
}

pub async fn ensure_guild(tx: &mut SqliteConnection, guild_id: i64) -> AppResult<()> {
    let Some(deleted) = sqlx::query(
        r#"SELECT deleted
        FROM guilds
        WHERE id = ?"#,
    )
    .bind(guild_id)
    .fetch_optional(tx)
    .await?
    else {
        app_bail!(StatusCode::NOT_FOUND, "GUILD_NOT_FOUND", "未找到群组");
    };
    if deleted.get("deleted") {
        app_bail!(StatusCode::NOT_FOUND, "GUILD_NOT_FOUND", "未找到群组");
    }
    Ok(())
}

pub async fn ensure_channel(
    tx: &mut SqliteConnection,
    guild_id: i64,
    channel_id: i64,
) -> AppResult<()> {
    ensure_guild(tx, guild_id).await?;
    let Some(deleted) = sqlx::query(
        r#"SELECT channels.deleted AS deleted
        FROM channels
        JOIN guilds
        ON guilds.id = channels.guild_id
        WHERE channels.id = ? AND guilds.id = ?"#,
    )
    .bind(channel_id)
    .bind(guild_id)
    .fetch_optional(tx)
    .await?
    else {
        app_bail!(StatusCode::NOT_FOUND, "CHANNEL_NOT_FOUND", "未找到频道");
    };
    if deleted.get("deleted") {
        app_bail!(StatusCode::NOT_FOUND, "CHANNEL_NOT_FOUND", "未找到频道");
    }
    Ok(())
}

pub async fn ensure_channel_message(
    tx: &mut SqliteConnection,
    guild_id: i64,
    channel_id: i64,
    message_id: i64,
) -> AppResult<()> {
    ensure_channel(tx, guild_id, channel_id).await?;
    let Some(deleted) = sqlx::query(
        r#"SELECT deleted
        FROM channel_messages
        WHERE id = ? AND channel_id = ?"#,
    )
    .bind(message_id)
    .bind(channel_id)
    .fetch_optional(tx)
    .await?
    else {
        app_bail!(StatusCode::NOT_FOUND, "MESSAGE_NOT_FOUND", "未找到消息");
    };
    if deleted.get("deleted") {
        app_bail!(StatusCode::NOT_FOUND, "MESSAGE_NOT_FOUND", "未找到消息");
    }
    Ok(())
}

pub async fn ensure_member(
    tx: &mut SqliteConnection,
    guild_id: i64,
    user_id: i64,
) -> AppResult<()> {
    ensure_guild(tx, guild_id).await?;
    let Some(deleted) = sqlx::query(
        r#"SELECT users.deleted AS deleted
        FROM members
        JOIN users
        ON members.user_id = users.id
        WHERE members.guild_id = ? AND users.id = ?"#,
    )
    .bind(guild_id)
    .bind(user_id)
    .fetch_optional(tx)
    .await?
    else {
        app_bail!(StatusCode::NOT_FOUND, "MEMBER_NOT_FOUND", "未找到成员");
    };
    if deleted.get("deleted") {
        app_bail!(StatusCode::NOT_FOUND, "MEMBER_NOT_FOUND", "未找到成员");
    }
    Ok(())
}
