use axum_extra::extract::cookie::{Cookie, CookieJar, SameSite};
use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use chrono::{DateTime, Utc};
use rand::{RngCore, rngs::OsRng};
use sha2::{Digest, Sha256};
use sqlx::{Postgres, Transaction};
use time::Duration;
use uuid::Uuid;

use crate::config::Config;

pub const SESSION_COOKIE: &str = "expenser_session";
pub const CSRF_COOKIE: &str = "expenser_csrf";

pub const SESSION_ABSOLUTE_DAYS: i64 = 30;
pub const SESSION_IDLE_DAYS: i64 = 14;

pub struct CreatedSession {
    pub id: Uuid,
    pub token: String,
    pub expires_at: DateTime<Utc>,
}

/// 32 bytes of OS randomness, URL-safe base64 without padding (43 chars).
pub fn generate_token() -> String {
    let mut bytes = [0u8; 32];
    OsRng.fill_bytes(&mut bytes);
    URL_SAFE_NO_PAD.encode(bytes)
}

pub fn generate_csrf_token() -> String {
    generate_token()
}

pub fn hash_token(token: &str) -> Vec<u8> {
    Sha256::digest(token.as_bytes()).to_vec()
}

/// Revoke expired/idle sessions opportunistically, then create a fresh session
/// in the caller's transaction.
pub async fn create_session_in_tx(
    transaction: &mut Transaction<'_, Postgres>,
    user_id: Uuid,
    ip: &str,
    user_agent: Option<&str>,
) -> Result<CreatedSession, sqlx::Error> {
    sqlx::query(
        r#"
        DELETE FROM sessions
        WHERE user_id = $1
          AND (expires_at <= now() OR last_seen_at <= now() - interval '14 days')
        "#,
    )
    .bind(user_id)
    .execute(&mut **transaction)
    .await?;

    let token = generate_token();
    let token_hash = hash_token(&token);

    let row: (Uuid, DateTime<Utc>) = sqlx::query_as(
        r#"
        INSERT INTO sessions (user_id, token_hash, expires_at, ip, user_agent)
        VALUES ($1, $2, now() + interval '30 days', $3, $4)
        RETURNING id, expires_at
        "#,
    )
    .bind(user_id)
    .bind(token_hash)
    .bind(ip)
    .bind(user_agent)
    .fetch_one(&mut **transaction)
    .await?;

    Ok(CreatedSession {
        id: row.0,
        token,
        expires_at: row.1,
    })
}

fn session_cookie(config: &Config, token: &str) -> Cookie<'static> {
    Cookie::build((SESSION_COOKIE, token.to_owned()))
        .path("/")
        .http_only(true)
        .same_site(SameSite::Lax)
        .secure(config.cookie_secure)
        .max_age(Duration::days(SESSION_ABSOLUTE_DAYS))
        .build()
}

fn csrf_cookie(config: &Config, token: &str) -> Cookie<'static> {
    Cookie::build((CSRF_COOKIE, token.to_owned()))
        .path("/")
        .http_only(false)
        .same_site(SameSite::Lax)
        .secure(config.cookie_secure)
        .max_age(Duration::days(SESSION_ABSOLUTE_DAYS))
        .build()
}

/// Set both the session and CSRF cookies. The CSRF cookie is intentionally
/// readable by JavaScript so the SPA can send the double-submit header.
pub fn set_auth_cookies(config: &Config, session_token: &str, csrf_token: &str) -> CookieJar {
    CookieJar::new()
        .add(session_cookie(config, session_token))
        .add(csrf_cookie(config, csrf_token))
}

pub fn refreshed_csrf_jar(config: &Config, jar: CookieJar, csrf_token: &str) -> CookieJar {
    jar.add(csrf_cookie(config, csrf_token))
}

pub fn clear_auth_cookies(config: &Config) -> CookieJar {
    let session = Cookie::build((SESSION_COOKIE, ""))
        .path("/")
        .http_only(true)
        .same_site(SameSite::Lax)
        .secure(config.cookie_secure)
        .max_age(Duration::ZERO)
        .build();

    let csrf = Cookie::build((CSRF_COOKIE, ""))
        .path("/")
        .http_only(false)
        .same_site(SameSite::Lax)
        .secure(config.cookie_secure)
        .max_age(Duration::ZERO)
        .build();

    CookieJar::new().add(session).add(csrf)
}
