use presence_rs::Presence;

use crate::satori::types::{Login, LoginStatus, User};

pub fn get_bot_user() -> User {
    User {
        id: "0".into(),
        name: Presence::Some("机器人".into()),
        nick: Presence::Some("机器人".into()),
        avatar: Presence::Null,
        is_bot: Presence::Some(true),
    }
}

pub fn get_login() -> Login {
    Login {
        sn: 0,
        platform: Presence::Some("sandbox".into()),
        user: Presence::Some(get_bot_user()),
        status: LoginStatus::Online,
        adapter: "sandbox".into(),
        features: Presence::Some(Vec::new()),
    }
}
