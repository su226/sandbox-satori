use std::collections::HashMap;

use presence_rs::Presence;
use serde::ser::SerializeStruct;
use serde::{Deserialize, Deserializer, Serialize, Serializer, de};
use serde_repr::{Deserialize_repr, Serialize_repr};
use time::Timestamp;

#[inline]
pub fn provide<T>(value: Option<T>) -> Presence<T> {
    match value {
        Some(value) => Presence::Some(value),
        None => Presence::Null,
    }
}

fn serialize_timestamp<S: Serializer>(value: &Timestamp, serializer: S) -> Result<S::Ok, S::Error> {
    serializer.serialize_f64(value.as_nanoseconds() as f64 / 1_000_000.0)
}

fn deserialize_timestamp<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<Timestamp, D::Error> {
    let value = f64::deserialize(deserializer)?;
    Timestamp::from_nanoseconds((value * 1_000_000.0) as i128)
        .map_err(|_| de::Error::custom(format_args!("timestamp {value} out of range")))
}

fn serialize_optional_timestamp<S: Serializer>(
    value: &Presence<Timestamp>,
    serializer: S,
) -> Result<S::Ok, S::Error> {
    match value {
        Presence::Some(value) => {
            serializer.serialize_some(&Some(value.as_nanoseconds() as f64 / 1_000_000.0))
        }
        Presence::Null => serializer.serialize_none(),
        Presence::Absent => serializer.serialize_none(),
    }
}

fn deserialize_optional_timestamp<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<Presence<Timestamp>, D::Error> {
    Option::<f64>::deserialize(deserializer).and_then(|opt| match opt {
        Some(value) => Ok(Presence::Some(
            Timestamp::from_nanoseconds((value * 1_000_000.0) as i128)
                .map_err(|_| de::Error::custom(format_args!("timestamp {value} out of range")))?,
        )),
        None => Ok(Presence::Null),
    })
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct User {
    pub id: String,
    #[serde(skip_serializing_if = "Presence::is_absent")]
    pub name: Presence<String>,
    #[serde(skip_serializing_if = "Presence::is_absent")]
    pub nick: Presence<String>,
    #[serde(skip_serializing_if = "Presence::is_absent")]
    pub avatar: Presence<String>,
    #[serde(skip_serializing_if = "Presence::is_absent")]
    pub is_bot: Presence<bool>,
}

#[derive(Serialize_repr, Deserialize_repr, Debug, Clone, PartialEq, Eq)]
#[repr(u8)]
pub enum LoginStatus {
    Offline = 0,
    Online = 1,
    Connect = 2,
    Disconnect = 3,
    Reconnect = 4,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct Login {
    pub sn: u8,
    #[serde(skip_serializing_if = "Presence::is_absent")]
    pub platform: Presence<String>,
    #[serde(skip_serializing_if = "Presence::is_absent")]
    pub user: Presence<User>,
    pub status: LoginStatus,
    pub adapter: String,
    #[serde(skip_serializing_if = "Presence::is_absent")]
    pub features: Presence<Vec<String>>,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct Argv {
    pub name: String,
    pub arguments: Vec<String>,
    pub options: HashMap<String, String>,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct Button {
    pub id: String,
}

#[derive(Serialize_repr, Deserialize_repr, Debug, Clone, PartialEq, Eq)]
#[repr(u8)]
pub enum ChannelType {
    Text = 0,
    Direct = 1,
    Category = 2,
    Voice = 3,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct Channel {
    pub id: String,
    #[serde(rename = "type")]
    pub channel_type: ChannelType,
    #[serde(skip_serializing_if = "Presence::is_absent")]
    pub name: Presence<String>,
    #[serde(skip_serializing_if = "Presence::is_absent")]
    pub parent_id: Presence<String>,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct Guild {
    pub id: String,
    #[serde(skip_serializing_if = "Presence::is_absent")]
    pub name: Presence<String>,
    #[serde(skip_serializing_if = "Presence::is_absent")]
    pub avatar: Presence<String>,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct Member {
    #[serde(skip_serializing_if = "Presence::is_absent")]
    pub user: Presence<User>,
    #[serde(skip_serializing_if = "Presence::is_absent")]
    pub nick: Presence<String>,
    #[serde(skip_serializing_if = "Presence::is_absent")]
    pub avatar: Presence<String>,
    #[serde(
        skip_serializing_if = "Presence::is_absent",
        serialize_with = "serialize_optional_timestamp",
        deserialize_with = "deserialize_optional_timestamp"
    )]
    pub joined_at: Presence<Timestamp>,
    #[serde(skip_serializing_if = "Presence::is_absent")]
    pub roles: Presence<Vec<Role>>,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct Role {
    pub id: String,
    #[serde(skip_serializing_if = "Presence::is_absent")]
    pub name: Presence<String>,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct Message {
    pub id: String,
    #[serde(skip_serializing_if = "Presence::is_absent")]
    pub content: Presence<String>,
    #[serde(skip_serializing_if = "Presence::is_absent")]
    pub channel: Presence<Channel>,
    #[serde(skip_serializing_if = "Presence::is_absent")]
    pub guild: Presence<Guild>,
    #[serde(skip_serializing_if = "Presence::is_absent")]
    pub member: Presence<Member>,
    #[serde(skip_serializing_if = "Presence::is_absent")]
    pub user: Presence<User>,
    #[serde(
        skip_serializing_if = "Presence::is_absent",
        serialize_with = "serialize_optional_timestamp",
        deserialize_with = "deserialize_optional_timestamp"
    )]
    pub created_at: Presence<Timestamp>,
    #[serde(
        skip_serializing_if = "Presence::is_absent",
        serialize_with = "serialize_optional_timestamp",
        deserialize_with = "deserialize_optional_timestamp"
    )]
    pub updated_at: Presence<Timestamp>,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct Event<R = ()> {
    pub sn: u32,
    #[serde(rename = "type")]
    pub event_type: String,
    #[serde(
        serialize_with = "serialize_timestamp",
        deserialize_with = "deserialize_timestamp"
    )]
    pub timestamp: Timestamp,
    pub login: Login,
    #[serde(skip_serializing_if = "Presence::is_absent")]
    pub argv: Presence<Argv>,
    #[serde(skip_serializing_if = "Presence::is_absent")]
    pub button: Presence<Button>,
    #[serde(skip_serializing_if = "Presence::is_absent")]
    pub channel: Presence<Channel>,
    #[serde(skip_serializing_if = "Presence::is_absent")]
    pub guild: Presence<Guild>,
    #[serde(skip_serializing_if = "Presence::is_absent")]
    pub member: Presence<Member>,
    #[serde(skip_serializing_if = "Presence::is_absent")]
    pub message: Presence<Message>,
    #[serde(skip_serializing_if = "Presence::is_absent")]
    pub operator: Presence<User>,
    #[serde(skip_serializing_if = "Presence::is_absent")]
    pub role: Presence<Role>,
    #[serde(skip_serializing_if = "Presence::is_absent")]
    pub user: Presence<User>,
    #[serde(skip_serializing_if = "Presence::is_absent")]
    pub referrer: Presence<R>,
}

impl Event {
    pub fn format_session(&self) -> String {
        let user_args = if let Presence::Some(user) = &self.user {
            format_args!("{}({})", user.nick.as_deref().unwrap_or("???"), user.id)
        } else {
            format_args!("???")
        };
        if let Presence::Some(guild) = &self.guild {
            format!(
                "[{}@{}({})]",
                user_args,
                guild.name.as_deref().unwrap_or("???"),
                guild.id
            )
        } else if let Presence::Some(channel) = &self.channel
            && channel.channel_type == ChannelType::Direct
        {
            format!("[{}@direct]", user_args)
        } else {
            format!("[{}@???]", user_args)
        }
    }
}

#[derive(Debug, Clone)]
pub enum WsOp {
    Event(Box<Event>),
    Ping,
    Pong,
    Identify(WsIdentifyBody),
    Ready(WsReadyBody),
    Meta(WsMetaBody),
}

impl<'de> Deserialize<'de> for WsOp {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        #[derive(Debug)]
        struct Literal<const V: u8>;

        impl<'de, const V: u8> Deserialize<'de> for Literal<V> {
            fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
                let value = u8::deserialize(deserializer)?;
                if value == V {
                    Ok(Literal::<V>)
                } else {
                    Err(serde::de::Error::custom("Invalid literal."))
                }
            }
        }

        #[derive(Deserialize, Debug)]
        #[serde(untagged)]
        pub enum WsOpTmp {
            Event {
                #[allow(unused)]
                op: Literal<0>,
                body: Box<Event>,
            },
            Ping {
                #[allow(unused)]
                op: Literal<1>,
            },
            Pong {
                #[allow(unused)]
                op: Literal<2>,
            },
            Identify {
                #[allow(unused)]
                op: Literal<3>,
                body: WsIdentifyBody,
            },
            Ready {
                #[allow(unused)]
                op: Literal<4>,
                body: WsReadyBody,
            },
            Meta {
                #[allow(unused)]
                op: Literal<5>,
                body: WsMetaBody,
            },
        }

        let tmp = WsOpTmp::deserialize(deserializer)?;
        Ok(match tmp {
            WsOpTmp::Event { body, .. } => WsOp::Event(body),
            WsOpTmp::Ping { .. } => WsOp::Ping,
            WsOpTmp::Pong { .. } => WsOp::Pong,
            WsOpTmp::Identify { body, .. } => WsOp::Identify(body),
            WsOpTmp::Ready { body, .. } => WsOp::Ready(body),
            WsOpTmp::Meta { body, .. } => WsOp::Meta(body),
        })
    }
}

impl Serialize for WsOp {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut state = serializer.serialize_struct("Protocol", 2)?;
        match self {
            WsOp::Event(body) => {
                state.serialize_field("op", &0)?;
                state.serialize_field("body", &body)?;
            }
            WsOp::Ping => {
                state.serialize_field("op", &1)?;
                state.serialize_field("body", &())?;
            }
            WsOp::Pong => {
                state.serialize_field("op", &2)?;
                state.serialize_field("body", &())?;
            }
            WsOp::Identify(body) => {
                state.serialize_field("op", &3)?;
                state.serialize_field("body", &body)?;
            }
            WsOp::Ready(body) => {
                state.serialize_field("op", &4)?;
                state.serialize_field("body", &body)?;
            }
            WsOp::Meta(body) => {
                state.serialize_field("op", &5)?;
                state.serialize_field("body", &body)?;
            }
        }
        state.end()
    }
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct WsIdentifyBody {
    #[serde(skip_serializing_if = "Presence::is_absent")]
    pub token: Presence<String>,
    #[serde(skip_serializing_if = "Presence::is_absent")]
    pub sn: Presence<u32>,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct WsReadyBody {
    pub logins: Vec<Login>,
    pub proxy_urls: Vec<String>,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct WsMetaBody {
    pub proxy_urls: Vec<String>,
}
