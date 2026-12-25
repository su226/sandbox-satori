mod channel_create;
mod channel_list;
mod channel_message_create;
mod channel_message_delete;
mod channel_message_list;
mod dialog_list;
mod download;
mod events;
mod guild_create;
mod member_add;
mod member_list;
mod member_remove;
mod upload;
mod user_create;
mod user_message_create;
mod user_message_delete;
mod user_message_list;

use axum::Router;
use axum::extract::DefaultBodyLimit;
use axum::middleware::from_fn_with_state;
use axum::routing::{get, post};

use crate::AppState;
use crate::middlewares::authorization;

pub fn get_router(state: AppState) -> Router<AppState> {
    let limit = DefaultBodyLimit::max(state.settings.body_size_limit);
    let router = Router::new()
        .route("/channel-create", post(channel_create::handler))
        .route("/channel-list", post(channel_list::handler))
        .route(
            "/channel-message-create",
            post(channel_message_create::handler),
        )
        .route(
            "/channel-message-delete",
            post(channel_message_delete::handler),
        )
        .route("/channel-message-list", post(channel_message_list::handler))
        .route("/guild-create", post(guild_create::handler))
        .route("/dialog-list", post(dialog_list::handler))
        .route("/member-add", post(member_add::handler))
        .route("/member-list", post(member_list::handler))
        .route("/member-remove", post(member_remove::handler))
        .route("/upload", post(upload::handler).layer(limit))
        .route("/user-create", post(user_create::handler))
        .route("/user-message-create", post(user_message_create::handler))
        .route("/user-message-delete", post(user_message_delete::handler))
        .route("/user-message-list", post(user_message_list::handler));
    let router = if !state.settings.token.is_empty() {
        router.route_layer(from_fn_with_state(state.clone(), authorization))
    } else {
        router
    };
    router
        .route("/download/{sha256}", get(download::handler))
        .route("/events", get(events::handler))
}
