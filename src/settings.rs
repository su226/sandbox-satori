use config::{Config, ConfigError, File};
use serde::Deserialize;

#[derive(Deserialize)]
pub struct Settings {
    #[serde(default = "default_bind")]
    pub bind: String,
    #[serde(default)]
    pub path: String,
    #[serde(default)]
    pub token: String,
    #[serde(default = "default_frontend_path")]
    pub frontend_path: String,
    #[serde(default = "default_body_size_limit")]
    pub body_size_limit: usize,
}

fn default_bind() -> String {
    "127.0.0.1:5140".into()
}

fn default_frontend_path() -> String {
    "frontend/dist".into()
}

fn default_body_size_limit() -> usize {
    2 * 1024 * 1024
}

impl Settings {
    pub fn read() -> Result<Self, ConfigError> {
        let config = Config::builder()
            .add_source(File::with_name("config").required(false))
            .build()?;
        config.try_deserialize()
    }
}
