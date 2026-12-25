pub mod events;
pub mod login_get;
pub mod message_create;
pub mod message_delete;
pub mod user_channel_create;
pub mod user_get;

use axum::Router;
use axum::extract::DefaultBodyLimit;
use axum::middleware::{from_fn, from_fn_with_state};
use axum::routing::{get, post};

use crate::AppState;
use crate::middlewares::{authorization, satori_user_id};

pub fn get_router(state: AppState) -> Router<AppState> {
    let limit = DefaultBodyLimit::max(state.settings.body_size_limit);
    let router = Router::new()
        .route("/v1/login.get", post(login_get::handler))
        .route(
            "/v1/message.create",
            post(message_create::handler).layer(limit),
        )
        .route("/v1/message.delete", post(message_delete::handler))
        .route(
            "/v1/user.channel.create",
            post(user_channel_create::handler),
        )
        .route("/v1/user.get", post(user_get::handler))
        .route_layer(from_fn(satori_user_id));
    let router = if !state.settings.token.is_empty() {
        router.route_layer(from_fn_with_state(state.clone(), authorization))
    } else {
        router
    };
    router.route("/v1/events", get(events::handler))
}
