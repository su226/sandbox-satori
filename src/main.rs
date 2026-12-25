mod error;
mod middlewares;
mod satori;
mod settings;
mod webui;

use std::path::PathBuf;
use std::sync::Arc;

use anyhow::bail;
use axum::Router;
use sqlx::sqlite::{SqliteConnectOptions, SqlitePoolOptions};
use sqlx::{SqliteConnection, SqlitePool};
use tokio::fs;
use tokio::net::TcpListener;
use tower_http::services::{ServeDir, ServeFile};

use crate::satori::events::EventPublisher as BotEventPublisher;
use crate::settings::Settings;
use crate::webui::events::EventPublisher as WebuiEventPublisher;

#[derive(Clone)]
struct AppState {
    pub settings: Arc<Settings>,
    pub pool: SqlitePool,
    pub bot_events: Arc<BotEventPublisher>,
    pub webui_events: Arc<WebuiEventPublisher>,
}

const CURRENT_VERSION: i32 = 1;

async fn migrate_database(conn: &mut SqliteConnection) -> sqlx::Result<i32> {
    let version: i32 = sqlx::query_scalar("SELECT version FROM metadata")
        .fetch_optional(&mut *conn)
        .await
        .ok()
        .flatten()
        .unwrap_or_default();
    if version == 0 {
        sqlx::raw_sql(
            r#"
            CREATE TABLE guilds(
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                name TEXT NOT NULL,
                created_at DATETIME NOT NULL DEFAULT (datetime('now')),
                deleted BOOLEAN NOT NULL DEFAULT 0
            );
            CREATE TABLE channels(
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                guild_id INTEGER NOT NULL REFERENCES guilds(id),
                name TEXT NOT NULL,
                created_at DATETIME NOT NULL DEFAULT (datetime('now')),
                deleted BOOLEAN NOT NULL DEFAULT 0
            );
            CREATE TABLE users(
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                name TEXT NOT NULL,
                created_at DATETIME NOT NULL DEFAULT (datetime('now')),
                deleted BOOLEAN NOT NULL DEFAULT 0
            );
            CREATE TABLE members(
                guild_id INTEGER NOT NULL REFERENCES guilds(id),
                user_id INTEGER NOT NULL REFERENCES users(id),
                PRIMARY KEY (guild_id, user_id)
            );
            CREATE TABLE channel_messages(
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                channel_id INTEGER NOT NULL REFERENCES channels(id),
                user_id INTEGER REFERENCES users(id),
                content TEXT NOT NULL,
                created_at DATETIME NOT NULL DEFAULT (datetime('now')),
                updated_at DATETIME,
                deleted BOOLEAN NOT NULL DEFAULT 0
            );
            CREATE TABLE user_messages(
                id INTEGER PRIMARY KEY,
                user_id INTEGER NOT NULL REFERENCES users(id),
                outgoing INTEGER NOT NULL,
                content TEXT NOT NULL,
                created_at DATETIME NOT NULL DEFAULT (datetime('now')),
                updated_at DATETIME,
                deleted BOOLEAN NOT NULL DEFAULT 0
            );
            CREATE TABLE metadata(version INTEGER);
            "#,
        )
        .execute(&mut *conn)
        .await?;
        sqlx::query("INSERT INTO metadata(version) VALUES (?)")
            .bind(CURRENT_VERSION)
            .execute(&mut *conn)
            .await?;
        return Ok(CURRENT_VERSION);
    }
    Ok(version)
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    env_logger::init();
    let settings = Arc::new(Settings::read()?);
    fs::create_dir_all("files").await?;
    let connect_options = SqliteConnectOptions::new()
        .create_if_missing(true)
        .filename("data.db");
    let pool = SqlitePoolOptions::new()
        .connect_with(connect_options)
        .await?;
    {
        let mut tx = pool.begin().await?;
        let version = migrate_database(&mut tx).await?;
        if version != CURRENT_VERSION {
            bail!("Cannot migrate database from version {}", version);
        }
        tx.commit().await?;
    }
    let state = AppState {
        settings: settings.clone(),
        pool,
        bot_events: Arc::new(BotEventPublisher::new()),
        webui_events: Arc::new(WebuiEventPublisher::new()),
    };
    let satori_router = crate::satori::routes::get_router(state.clone());
    let api_router = crate::webui::routes::get_router(state.clone());
    let router = Router::new();
    let router = if settings.path.is_empty() || settings.path == "/" {
        router.merge(satori_router)
    } else {
        router.nest(&settings.path, satori_router)
    };
    let router = router.nest("/api", api_router).with_state(state);
    let router = if settings.frontend_path.is_empty() {
        router
    } else {
        let mut index_path = PathBuf::new();
        index_path.push(&settings.frontend_path);
        index_path.push("index.html");
        router.fallback_service(
            ServeDir::new(&settings.frontend_path).fallback(ServeFile::new(index_path)),
        )
    };
    let listener = TcpListener::bind(&settings.bind).await?;
    axum::serve(listener, router).await?;
    Ok(())
}
