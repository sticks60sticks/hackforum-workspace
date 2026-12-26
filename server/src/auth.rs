use argon2::{
    Argon2,
    password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString},
};
use axum::{
    Json,
    extract::{FromRequestParts, State},
    http::{StatusCode, header, request::Parts},
    response::IntoResponse,
};
use rand_core::OsRng;
use serde::Deserialize;
use uuid::Uuid;

use crate::AppState;

const SESSION_SECONDS: i64 = 7 * 24 * 60 * 60;

#[derive(Deserialize)]
pub struct Credentials {
    username: String,
    password: String,
}

pub struct User {
    pub id: i64,
    pub name: String,
    token: String,
}

fn internal_error<E>(_: E) -> StatusCode {
    StatusCode::INTERNAL_SERVER_ERROR
}

pub async fn register(
    State(state): State<AppState>,
    Json(credentials): Json<Credentials>,
) -> Result<StatusCode, StatusCode> {
    let username = credentials.username.trim();
    let valid_name = (3..=20).contains(&username.len())
        && username
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || character == '_');
    if !valid_name || !(8..=128).contains(&credentials.password.len()) {
        return Err(StatusCode::BAD_REQUEST);
    }

    let password = credentials.password;
    let password_hash = tokio::task::spawn_blocking(move || {
        let salt = SaltString::generate(&mut OsRng);
        Argon2::default()
            .hash_password(password.as_bytes(), &salt)
            .map(|hash| hash.to_string())
    })
    .await
    .map_err(internal_error)?
    .map_err(internal_error)?;

    sqlx::query("INSERT INTO users (username, password_hash) VALUES (?, ?)")
        .bind(username)
        .bind(password_hash)
        .execute(&state.db)
        .await
        .map_err(|error| {
            if let sqlx::Error::Database(database_error) = &error
                && database_error.is_unique_violation()
            {
                return StatusCode::CONFLICT;
            }
            internal_error(error)
        })?;

    Ok(StatusCode::CREATED)
}

pub async fn login(
    State(state): State<AppState>,
    Json(credentials): Json<Credentials>,
) -> Result<impl IntoResponse, StatusCode> {
    let Some((user_id, stored_hash)) = sqlx::query_as::<_, (i64, String)>(
        "SELECT id, password_hash FROM users WHERE username = ?",
    )
    .bind(credentials.username.trim())
    .fetch_optional(&state.db)
    .await
    .map_err(internal_error)?
    else {
        return Err(StatusCode::UNAUTHORIZED);
    };

    let password = credentials.password;
    let valid = tokio::task::spawn_blocking(move || {
        PasswordHash::new(&stored_hash).is_ok_and(|hash| {
            Argon2::default()
                .verify_password(password.as_bytes(), &hash)
                .is_ok()
        })
    })
    .await
    .map_err(internal_error)?;
    if !valid {
        return Err(StatusCode::UNAUTHORIZED);
    }

    let token = Uuid::new_v4().to_string();
    sqlx::query("INSERT INTO sessions (token, user_id) VALUES (?, ?)")
        .bind(&token)
        .bind(user_id)
        .execute(&state.db)
        .await
        .map_err(internal_error)?;

    let cookie =
        format!("sid={token}; HttpOnly; SameSite=Strict; Path=/; Max-Age={SESSION_SECONDS}");
    Ok(([(header::SET_COOKIE, cookie)], StatusCode::NO_CONTENT))
}

pub async fn logout(
    State(state): State<AppState>,
    user: User,
) -> Result<impl IntoResponse, StatusCode> {
    sqlx::query("DELETE FROM sessions WHERE token = ?")
        .bind(user.token)
        .execute(&state.db)
        .await
        .map_err(internal_error)?;

    let cookie = "sid=; HttpOnly; SameSite=Strict; Path=/; Max-Age=0";
    Ok(([(header::SET_COOKIE, cookie)], StatusCode::NO_CONTENT))
}

impl FromRequestParts<AppState> for User {
    type Rejection = StatusCode;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let token = parts
            .headers
            .get(header::COOKIE)
            .and_then(|value| value.to_str().ok())
            .and_then(|cookie| {
                cookie
                    .split(';')
                    .map(str::trim)
                    .find_map(|part| part.strip_prefix("sid="))
            })
            .ok_or(StatusCode::UNAUTHORIZED)?
            .to_owned();

        let Some((id, name)) = sqlx::query_as::<_, (i64, String)>(
            "SELECT u.id, u.username FROM sessions s
             JOIN users u ON u.id = s.user_id
             WHERE s.token = ? AND s.created_at > unixepoch() - ?",
        )
        .bind(&token)
        .bind(SESSION_SECONDS)
        .fetch_optional(&state.db)
        .await
        .map_err(internal_error)?
        else {
            return Err(StatusCode::UNAUTHORIZED);
        };

        Ok(User { id, name, token })
    }
}
