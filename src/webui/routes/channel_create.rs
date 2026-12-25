use axum::Json;
use axum::extract::State;
use presence_rs::Presence;
use serde::{Deserialize, Serialize};
use time::Timestamp;

use crate::AppState;
use crate::error::AppResult;
use crate::satori::login::get_login;
use crate::satori::types::{Channel, ChannelType, Event as SatoriEvent, Guild};
use crate::webui::events::Event as WebuiEvent;
use crate::webui::utils::ensure_guild;

#[derive(Deserialize)]
pub struct ChannelCreateParams {
    guild_id: i64,
    name: String,
}

#[derive(Serialize)]
pub struct ChannelCreateResult {
    id: i64,
}

pub async fn handler(
    State(state): State<AppState>,
    Json(params): Json<ChannelCreateParams>,
) -> AppResult<Json<ChannelCreateResult>> {
    let mut tx = state.pool.begin().await?;
    ensure_guild(&mut tx, params.guild_id).await?;
    let id = sqlx::query("INSERT INTO channels(guild_id, name) VALUES (?, ?)")
        .bind(params.guild_id)
        .bind(&params.name)
        .execute(&mut *tx)
        .await?
        .last_insert_rowid();
    let guild_name = sqlx::query_scalar("SELECT name FROM guilds WHERE id = ?")
        .bind(params.guild_id)
        .fetch_one(&mut *tx)
        .await?;
    tx.commit().await?;
    let now = Timestamp::now();
    state.webui_events.publish(WebuiEvent::ChannelCreated {
        guild_id: params.guild_id,
        channel_id: id,
        name: params.name.clone(),
        timestamp: now,
    });
    state.bot_events.publish(SatoriEvent {
        sn: 0,
        event_type: "channel-added".into(),
        timestamp: now,
        login: get_login(),
        argv: Presence::Null,
        button: Presence::Null,
        channel: Presence::Some(Channel {
            id: (-id).to_string(),
            channel_type: ChannelType::Text,
            name: Presence::Some(params.name),
            parent_id: Presence::Null,
        }),
        guild: Presence::Some(Guild {
            id: params.guild_id.to_string(),
            name: Presence::Some(guild_name),
            avatar: Presence::Null,
        }),
        member: Presence::Null,
        message: Presence::Null,
        operator: Presence::Null,
        role: Presence::Null,
        user: Presence::Null,
        referrer: Presence::Null,
    });
    Ok(Json(ChannelCreateResult { id }))
}
