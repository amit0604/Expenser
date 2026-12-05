//! Opaque email tokens (verify + password reset). Plaintext is shown once to
//! the mailer; only SHA-256 hashes are stored.

use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use chrono::{Duration, Utc};
use rand::{RngCore, rngs::OsRng};
use sha2::{Digest, Sha256};
use sqlx::{PgPool, Postgres, Transaction};
use uuid::Uuid;

use crate::error::ApiError;

pub const PURPOSE_VERIFY_EMAIL: &str = "verify_email";
pub const PURPOSE_RESET_PASSWORD: &str = "reset_password";

const TOKEN_BYTES: usize = 32;
const VERIFY_TTL_HOURS: i64 = 48;
const RESET_TTL_HOURS: i64 = 1;

fn hash_token(plaintext: &str) -> Vec<u8> {
    Sha256::digest(plaintext.as_bytes()).to_vec()
}

fn new_plaintext_token() -> String {
    let mut bytes = [0u8; TOKEN_BYTES];
    OsRng.fill_bytes(&mut bytes);
    URL_SAFE_NO_PAD.encode(bytes)
}

pub struct IssuedToken {
    pub plaintext: String,
}

/// Invalidate outstanding tokens for this purpose and issue a fresh one.
pub async fn issue(
    tx: &mut Transaction<'_, Postgres>,
    user_id: Uuid,
    purpose: &str,
) -> Result<IssuedToken, ApiError> {
    sqlx::query(
        r#"
        UPDATE email_tokens
        SET consumed_at = now()
        WHERE user_id = $1
          AND purpose = $2
          AND consumed_at IS NULL
        "#,
    )
    .bind(user_id)
    .bind(purpose)
    .execute(&mut **tx)
    .await?;

    let plaintext = new_plaintext_token();
    let token_hash = hash_token(&plaintext);
    let hours = if purpose == PURPOSE_RESET_PASSWORD {
        RESET_TTL_HOURS
    } else {
        VERIFY_TTL_HOURS
    };
    let expires_at = Utc::now() + Duration::hours(hours);

    sqlx::query(
        r#"
        INSERT INTO email_tokens (user_id, purpose, token_hash, expires_at)
        VALUES ($1, $2, $3, $4)
        "#,
    )
    .bind(user_id)
    .bind(purpose)
    .bind(&token_hash)
    .bind(expires_at)
    .execute(&mut **tx)
    .await?;

    Ok(IssuedToken { plaintext })
}

/// Consume a valid token. Returns the owning user id.
pub async fn consume(pool: &PgPool, purpose: &str, plaintext: &str) -> Result<Uuid, ApiError> {
    let token_hash = hash_token(plaintext.trim());
    let row: Option<(Uuid,)> = sqlx::query_as(
        r#"
        UPDATE email_tokens
        SET consumed_at = now()
        WHERE token_hash = $1
          AND purpose = $2
          AND consumed_at IS NULL
          AND expires_at > now()
        RETURNING user_id
        "#,
    )
    .bind(&token_hash)
    .bind(purpose)
    .fetch_optional(pool)
    .await?;

    row.map(|(id,)| id).ok_or_else(|| {
        ApiError::bad_request("invalid_or_expired_token", "Invalid or expired token.")
    })
}
