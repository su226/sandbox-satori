use log::warn;
use serde::Serialize;
use time::Timestamp;
use tokio::sync::broadcast;

#[derive(Clone, Serialize)]
#[serde(tag = "type")]
pub enum Event {
    #[serde(rename = "authorized")]
    Authorized,
    #[serde(rename = "guild-created")]
    GuildCreated {
        guild_id: i64,
        name: String,
        #[serde(serialize_with = "crate::webui::utils::serialize_timestamp")]
        timestamp: Timestamp,
    },
    #[serde(rename = "channel-created")]
    ChannelCreated {
        guild_id: i64,
        channel_id: i64,
        name: String,
        #[serde(serialize_with = "crate::webui::utils::serialize_timestamp")]
        timestamp: Timestamp,
    },
    #[serde(rename = "user-created")]
    UserCreated {
        user_id: i64,
        name: String,
        #[serde(serialize_with = "crate::webui::utils::serialize_timestamp")]
        timestamp: Timestamp,
    },
    #[serde(rename = "member-added")]
    MemberAdded {
        guild_id: i64,
        user_id: i64,
        name: String,
        #[serde(serialize_with = "crate::webui::utils::serialize_timestamp")]
        timestamp: Timestamp,
    },
    #[serde(rename = "member-removed")]
    MemberRemoved {
        guild_id: i64,
        user_id: i64,
        #[serde(serialize_with = "crate::webui::utils::serialize_timestamp")]
        timestamp: Timestamp,
    },
    #[serde(rename = "channel-message-created")]
    ChannelMessageCreated {
        guild_id: i64,
        channel_id: i64,
        user_id: i64,
        user_name: String,
        message_id: i64,
        channel_name: String,
        content: String,
        #[serde(serialize_with = "crate::webui::utils::serialize_timestamp")]
        timestamp: Timestamp,
    },
    #[serde(rename = "user-message-created")]
    UserMessageCreated {
        user_id: i64,
        outgoing: bool,
        message_id: i64,
        content: String,
        #[serde(serialize_with = "crate::webui::utils::serialize_timestamp")]
        timestamp: Timestamp,
    },
    #[serde(rename = "channel-message-deleted")]
    ChannelMessageDeleted { channel_id: i64, message_id: i64 },
    #[serde(rename = "user-message-deleted")]
    UserMessageDeleted { user_id: i64, message_id: i64 },
}

pub struct EventPublisher {
    tx: broadcast::Sender<Event>,
}

impl EventPublisher {
    pub fn new() -> Self {
        EventPublisher {
            tx: broadcast::channel(100).0,
        }
    }

    pub fn publish(&self, event: Event) {
        if let Err(err) = self.tx.send(event) {
            warn!("Publish WebUI event failed: {err}")
        }
    }

    pub fn subscribe(&self) -> broadcast::Receiver<Event> {
        self.tx.subscribe()
    }
}
