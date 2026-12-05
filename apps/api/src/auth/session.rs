use axum_extra::extract::cookie::{Cookie, CookieJar, SameSite};
use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use chrono::{DateTime, Utc};
use rand::{RngCore, rngs::OsRng};
use serde::Serialize;
use sha2::{Digest, Sha256};
use sqlx::{PgPool, Postgres, Transaction};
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

// ---------------------------------------------------------------------------
// Session inventory (no raw tokens — hashed lookup only)
// ---------------------------------------------------------------------------

#[derive(Debug, sqlx::FromRow)]
struct SessionRow {
    id: Uuid,
    created_at: DateTime<Utc>,
    last_seen_at: DateTime<Utc>,
    expires_at: DateTime<Utc>,
    ip: Option<String>,
    user_agent: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionView {
    pub id: Uuid,
    pub created_at: String,
    pub last_seen_at: String,
    pub expires_at: String,
    pub ip: Option<String>,
    pub user_agent: Option<String>,
    pub current: bool,
}

/// Truncate / mask stored client IP for inventory payloads.
pub fn redact_ip(ip: Option<&str>) -> Option<String> {
    let raw = ip?.trim();
    if raw.is_empty() {
        return None;
    }
    if let Ok(addr) = raw.parse::<std::net::IpAddr>() {
        return Some(match addr {
            std::net::IpAddr::V4(v4) => {
                let o = v4.octets();
                format!("{}.{}.{}.x", o[0], o[1], o[2])
            }
            std::net::IpAddr::V6(v6) => {
                let seg = v6.segments();
                format!("{:x}:{:x}:{:x}:…", seg[0], seg[1], seg[2])
            }
        });
    }
    // Non-IP / opaque peer string — keep a short prefix only.
    let truncated: String = raw.chars().take(24).collect();
    Some(if raw.chars().count() > 24 {
        format!("{truncated}…")
    } else {
        truncated
    })
}

/// Truncate user-agent so inventory cannot dump full fingerprint strings.
pub fn redact_user_agent(ua: Option<&str>) -> Option<String> {
    let raw = ua?.trim();
    if raw.is_empty() {
        return None;
    }
    let truncated: String = raw.chars().take(96).collect();
    Some(if raw.chars().count() > 96 {
        format!("{truncated}…")
    } else {
        truncated
    })
}

pub async fn list_sessions_for_user(
    pool: &PgPool,
    user_id: Uuid,
    current_session_id: Uuid,
) -> Result<Vec<SessionView>, sqlx::Error> {
    let rows = sqlx::query_as::<_, SessionRow>(
        r#"
        SELECT id, created_at, last_seen_at, expires_at, ip, user_agent
        FROM sessions
        WHERE user_id = $1
          AND expires_at > now()
        ORDER BY last_seen_at DESC
        "#,
    )
    .bind(user_id)
    .fetch_all(pool)
    .await?;

    Ok(rows
        .into_iter()
        .map(|row| SessionView {
            current: row.id == current_session_id,
            id: row.id,
            created_at: row.created_at.to_rfc3339(),
            last_seen_at: row.last_seen_at.to_rfc3339(),
            expires_at: row.expires_at.to_rfc3339(),
            ip: redact_ip(row.ip.as_deref()),
            user_agent: redact_user_agent(row.user_agent.as_deref()),
        })
        .collect())
}

/// Delete one session owned by `user_id`. Returns whether a row was removed.
pub async fn revoke_owned_session(
    pool: &PgPool,
    user_id: Uuid,
    session_id: Uuid,
) -> Result<bool, sqlx::Error> {
    let result = sqlx::query(
        r#"
        DELETE FROM sessions
        WHERE id = $1 AND user_id = $2
        "#,
    )
    .bind(session_id)
    .bind(user_id)
    .execute(pool)
    .await?;
    Ok(result.rows_affected() > 0)
}

/// Delete every session for `user_id` except `keep_session_id`.
pub async fn revoke_other_sessions(
    pool: &PgPool,
    user_id: Uuid,
    keep_session_id: Uuid,
) -> Result<u64, sqlx::Error> {
    let result = sqlx::query(
        r#"
        DELETE FROM sessions
        WHERE user_id = $1 AND id <> $2
        "#,
    )
    .bind(user_id)
    .bind(keep_session_id)
    .execute(pool)
    .await?;
    Ok(result.rows_affected())
}

#[cfg(test)]
mod inventory_tests {
    use super::{redact_ip, redact_user_agent};

    #[test]
    fn ipv4_is_masked() {
        assert_eq!(
            redact_ip(Some("203.0.113.44")),
            Some("203.0.113.x".to_owned())
        );
    }

    #[test]
    fn user_agent_is_truncated() {
        let long = "A".repeat(120);
        let redacted = redact_user_agent(Some(&long)).unwrap();
        assert!(redacted.ends_with('…'));
        assert!(redacted.chars().count() <= 97);
    }
}
