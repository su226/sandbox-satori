use axum::Json;
use axum::extract::State;
use presence_rs::Presence;
use serde::{Deserialize, Serialize};
use time::Timestamp;

use crate::AppState;
use crate::error::AppResult;
use crate::satori::login::get_login;
use crate::satori::types::{Event as SatoriEvent, Guild, Member, User};
use crate::webui::events::Event as WebuiEvent;
use crate::webui::utils::{ensure_guild, ensure_member};

#[derive(Deserialize)]
pub struct MemberRemoveParams {
    guild_id: i64,
    user_id: i64,
}

#[derive(Serialize)]
pub struct MemberRemoveResult {
    success: bool,
}

pub async fn handler(
    State(state): State<AppState>,
    Json(params): Json<MemberRemoveParams>,
) -> AppResult<Json<MemberRemoveResult>> {
    let mut tx = state.pool.begin().await?;
    ensure_guild(&mut tx, params.guild_id).await?;
    ensure_member(&mut tx, params.guild_id, params.user_id).await?;
    let exists = sqlx::query("SELECT 1 FROM members WHERE guild_id = ? AND user_id = ?")
        .bind(params.guild_id)
        .bind(params.user_id)
        .fetch_optional(&mut *tx)
        .await?;
    if exists.is_none() {
        return Ok(Json(MemberRemoveResult { success: false }));
    }
    sqlx::query("DELETE FROM members WHERE guild_id = ? AND user_id = ?")
        .bind(params.guild_id)
        .bind(params.user_id)
        .execute(&mut *tx)
        .await?;
    let guild_name = sqlx::query_scalar("SELECT name FROM guilds WHERE id = ?")
        .bind(params.guild_id)
        .fetch_one(&mut *tx)
        .await?;
    let user_name: String = sqlx::query_scalar("SELECT name FROM users WHERE id = ?")
        .bind(params.user_id)
        .fetch_one(&mut *tx)
        .await?;
    tx.commit().await?;
    let now = Timestamp::now();
    state.webui_events.publish(WebuiEvent::MemberRemoved {
        guild_id: params.guild_id,
        user_id: params.user_id,
        timestamp: now,
    });
    let satori_user = User {
        id: params.user_id.to_string(),
        name: Presence::Some(user_name.clone()),
        nick: Presence::Some(user_name),
        avatar: Presence::Null,
        is_bot: Presence::Some(false),
    };
    state.bot_events.publish(SatoriEvent {
        sn: 0,
        event_type: "guild-member-removed".into(),
        timestamp: now,
        login: get_login(),
        argv: Presence::Null,
        button: Presence::Null,
        channel: Presence::Null,
        guild: Presence::Some(Guild {
            id: params.guild_id.to_string(),
            name: Presence::Some(guild_name),
            avatar: Presence::Null,
        }),
        member: Presence::Some(Member {
            user: Presence::Some(satori_user.clone()),
            nick: Presence::Null,
            avatar: Presence::Null,
            joined_at: Presence::Null,
            roles: Presence::Null,
        }),
        message: Presence::Null,
        operator: Presence::Null,
        role: Presence::Null,
        user: Presence::Some(satori_user),
        referrer: Presence::Null,
    });
    Ok(Json(MemberRemoveResult { success: true }))
}
