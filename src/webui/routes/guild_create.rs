use axum::Json;
use axum::extract::State;
use presence_rs::Presence;
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;

use crate::AppState;
use crate::error::AppResult;
use crate::satori::login::get_login;
use crate::satori::types::{Event as SatoriEvent, Guild};
use crate::webui::events::Event as WebuiEvent;

#[derive(Deserialize)]
pub struct GuildCreateParams {
    name: String,
}

#[derive(Serialize)]
pub struct GuildCreateResult {
    id: i64,
}

pub async fn handler(
    State(state): State<AppState>,
    Json(params): Json<GuildCreateParams>,
) -> AppResult<Json<GuildCreateResult>> {
    let mut tx = state.pool.begin().await?;
    let id = sqlx::query("INSERT INTO guilds(name) VALUES (?)")
        .bind(&params.name)
        .execute(&mut *tx)
        .await?
        .last_insert_rowid();
    let created_at: OffsetDateTime =
        sqlx::query_scalar("SELECT created_at FROM guilds WHERE id = ?")
            .bind(id)
            .fetch_one(&mut *tx)
            .await?;
    tx.commit().await?;
    state.webui_events.publish(WebuiEvent::GuildCreated {
        guild_id: id,
        name: params.name.to_string(),
        timestamp: created_at.into(),
    });
    state.bot_events.publish(SatoriEvent {
        sn: 0,
        event_type: "guild-added".into(),
        timestamp: created_at.into(),
        login: get_login(),
        argv: Presence::Null,
        button: Presence::Null,
        channel: Presence::Null,
        guild: Presence::Some(Guild {
            id: id.to_string(),
            name: Presence::Some(params.name),
            avatar: Presence::Null,
        }),
        member: Presence::Null,
        message: Presence::Null,
        operator: Presence::Null,
        role: Presence::Null,
        user: Presence::Null,
        referrer: Presence::Null,
    });
    Ok(Json(GuildCreateResult { id }))
}
