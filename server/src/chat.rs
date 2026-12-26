use std::time::{Duration, Instant};

use axum::{
    Json,
    extract::{
        Path, State,
        ws::{Message, WebSocket, WebSocketUpgrade},
    },
    http::{HeaderMap, StatusCode, header},
    response::Response,
};
use serde::{Deserialize, Serialize};
use tokio::sync::broadcast::{Receiver, error::RecvError};

use crate::{AppState, auth::User};

#[derive(Clone, Serialize, sqlx::FromRow)]
pub struct Post {
    id: i64,
    thread_id: i64,
    author: String,
    body: String,
    ts: i64,
}

#[derive(Serialize, sqlx::FromRow)]
pub struct Thread {
    id: i64,
    title: String,
}

#[derive(Deserialize)]
pub struct NewThread {
    title: String,
}

fn internal_error<E>(_: E) -> StatusCode {
    StatusCode::INTERNAL_SERVER_ERROR
}

pub async fn list_threads(
    State(state): State<AppState>,
    _user: User,
) -> Result<Json<Vec<Thread>>, StatusCode> {
    sqlx::query_as::<_, Thread>("SELECT id, title FROM threads ORDER BY id DESC LIMIT 50")
        .fetch_all(&state.db)
        .await
        .map(Json)
        .map_err(internal_error)
}

pub async fn create_thread(
    State(state): State<AppState>,
    _user: User,
    Json(new_thread): Json<NewThread>,
) -> Result<StatusCode, StatusCode> {
    let title = new_thread.title.trim();
    if title.is_empty() || title.chars().count() > 80 {
        return Err(StatusCode::BAD_REQUEST);
    }
    sqlx::query("INSERT INTO threads (title) VALUES (?)")
        .bind(title)
        .execute(&state.db)
        .await
        .map_err(internal_error)?;
    Ok(StatusCode::CREATED)
}

pub async fn websocket(
    upgrade: WebSocketUpgrade,
    Path(thread_id): Path<i64>,
    State(state): State<AppState>,
    user: User,
    headers: HeaderMap,
) -> Result<Response, StatusCode> {
    let origin = headers
        .get(header::ORIGIN)
        .and_then(|value| value.to_str().ok());
    let host = headers
        .get(header::HOST)
        .and_then(|value| value.to_str().ok());
    if origin.and_then(|value| value.split_once("://").map(|(_, rest)| rest)) != host {
        return Err(StatusCode::FORBIDDEN);
    }

    let exists: Option<i64> = sqlx::query_scalar("SELECT id FROM threads WHERE id = ?")
        .bind(thread_id)
        .fetch_optional(&state.db)
        .await
        .map_err(internal_error)?;
    if exists.is_none() {
        return Err(StatusCode::NOT_FOUND);
    }

    Ok(upgrade
        .max_message_size(4096)
        .on_upgrade(move |socket| run_chat(socket, state, user, thread_id)))
}

async fn send(socket: &mut WebSocket, post: &Post) -> bool {
    match serde_json::to_string(post) {
        Ok(json) => socket.send(Message::Text(json.into())).await.is_ok(),
        Err(error) => {
            eprintln!("Could not encode chat post: {error}");
            false
        }
    }
}

async fn run_chat(mut socket: WebSocket, state: AppState, user: User, thread_id: i64) {
    let receiver = state.posts.subscribe();
    let history = sqlx::query_as::<_, Post>(
        "SELECT p.id, p.thread_id, u.username AS author, p.body, p.created_at AS ts
         FROM posts p JOIN users u ON u.id = p.user_id
         WHERE p.thread_id = ?
         ORDER BY p.id DESC LIMIT 50",
    )
    .bind(thread_id)
    .fetch_all(&state.db)
    .await;

    let mut last_seen = match history {
        Ok(mut posts) => {
            posts.reverse();
            for post in &posts {
                if !send(&mut socket, post).await {
                    return;
                }
            }
            posts.last().map_or(0, |post| post.id)
        }
        Err(error) => {
            eprintln!("Could not load history for thread {thread_id}: {error}");
            return;
        }
    };

    chat_loop(socket, state, user, thread_id, receiver, &mut last_seen).await;
}

async fn chat_loop(
    mut socket: WebSocket,
    state: AppState,
    user: User,
    thread_id: i64,
    mut receiver: Receiver<Post>,
    last_seen: &mut i64,
) {
    let mut last_sent: Option<Instant> = None;
    loop {
        tokio::select! {
            incoming = socket.recv() => match incoming {
                Some(Ok(Message::Text(text))) => {
                    if last_sent.is_some_and(|sent| sent.elapsed() < Duration::from_millis(500)) {
                        continue;
                    }
                    last_sent = Some(Instant::now());
                    persist_post(&state, &user, thread_id, text.as_str()).await;
                }
                Some(Ok(Message::Close(_))) | Some(Err(_)) | None => break,
                _ => {}
            },
            received = receiver.recv() => match received {
                Ok(post) if post.thread_id == thread_id && post.id > *last_seen => {
                    if !send(&mut socket, &post).await {
                        break;
                    }
                    *last_seen = post.id;
                }
                Ok(_) | Err(RecvError::Lagged(_)) => {}
                Err(RecvError::Closed) => break,
            },
        }
    }
}

async fn persist_post(state: &AppState, user: &User, thread_id: i64, text: &str) {
    let body = text.trim();
    if body.is_empty() || body.chars().count() > 500 {
        return;
    }

    let saved = sqlx::query_as::<_, (i64, i64)>(
        "INSERT INTO posts (thread_id, user_id, body)
         VALUES (?, ?, ?) RETURNING id, created_at",
    )
    .bind(thread_id)
    .bind(user.id)
    .bind(body)
    .fetch_one(&state.db)
    .await;

    match saved {
        Ok((id, ts)) => {
            let _ = state.posts.send(Post {
                id,
                thread_id,
                author: user.name.clone(),
                body: body.to_owned(),
                ts,
            });
        }
        Err(error) => eprintln!("Could not save chat post: {error}"),
    }
}
