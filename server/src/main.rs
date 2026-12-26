mod auth;
mod chat;

use axum::{
    Router,
    http::{HeaderValue, Method, header},
    routing::{get, post},
};
use sqlx::{
    SqlitePool,
    sqlite::{SqliteConnectOptions, SqlitePoolOptions},
};
use std::{path::Path, str::FromStr};
use tokio::sync::broadcast;
use tower_http::{
    cors::{AllowOrigin, CorsLayer},
    services::ServeDir,
};

#[derive(Clone)]
struct AppState {
    db: SqlitePool,
    posts: broadcast::Sender<chat::Post>,
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let db_path = std::env::var("DB_PATH").unwrap_or_else(|_| "data/forum.db".to_owned());
    if let Some(parent) = Path::new(&db_path).parent()
        && !parent.as_os_str().is_empty()
    {
        tokio::fs::create_dir_all(parent).await?;
    }

    let options = SqliteConnectOptions::from_str(&format!("sqlite:{db_path}"))?
        .create_if_missing(true)
        .foreign_keys(true);
    let db = SqlitePoolOptions::new().connect_with(options).await?;
    sqlx::raw_sql(include_str!("../schema.sql"))
        .execute(&db)
        .await?;
    sqlx::query("DELETE FROM sessions WHERE created_at <= unixepoch() - 604800")
        .execute(&db)
        .await?;

    let allowed_origins = [
        HeaderValue::from_static("tauri://localhost"),
        HeaderValue::from_static("http://tauri.localhost"),
    ];
    let cors = CorsLayer::new()
        .allow_origin(AllowOrigin::list(allowed_origins))
        .allow_methods([Method::GET, Method::POST])
        .allow_headers([header::CONTENT_TYPE])
        .allow_credentials(true);

    let (posts, _) = broadcast::channel(256);
    let app = Router::new()
        .route("/health", get(|| async { axum::http::StatusCode::OK }))
        .route("/api/register", post(auth::register))
        .route("/api/login", post(auth::login))
        .route("/api/logout", post(auth::logout))
        .route(
            "/api/threads",
            get(chat::list_threads).post(chat::create_thread),
        )
        .route("/ws/{thread_id}", get(chat::websocket))
        .fallback_service(ServeDir::new("static"))
        .layer(cors)
        .with_state(AppState { db, posts });

    let address = std::env::var("BIND_ADDR").unwrap_or_else(|_| "127.0.0.1:3000".to_owned());
    let listener = tokio::net::TcpListener::bind(&address).await?;
    println!("Hackforum listening on {address}");
    axum::serve(listener, app).await?;
    Ok(())
}
