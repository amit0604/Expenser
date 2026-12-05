//! TOTP 2FA routes.
//!
//! Flow:
//!   1. `POST /api/auth/totp/setup`   — generate secret + provisioning URI, return QR data
//!   2. `POST /api/auth/totp/enable`  — verify a code and persist (encrypts secret)
//!   3. `POST /api/auth/totp/disable` — verify password, then remove TOTP
//!
//! Login enforcement is in `auth/routes.rs` (after M7: check totp_enabled, require code).

use axum::{Json, extract::State};
use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use uuid::Uuid;

use crate::{
    AppState,
    audit::{self, AuditEntry},
    auth::CurrentUser,
    bank_sync::encryption,
    error::ApiError,
    validation::JsonBody,
};

// ---------------------------------------------------------------------------
// TOTP helpers
// ---------------------------------------------------------------------------

const ISSUER: &str = "Expenser";

pub(crate) fn make_totp(secret_bytes: &[u8]) -> Result<totp_rs::TOTP, ApiError> {
    totp_rs::TOTP::new(
        totp_rs::Algorithm::SHA1,
        6,
        1,
        30,
        secret_bytes.to_vec(),
        Some(ISSUER.to_owned()),
        // account name is set by caller
        String::new(),
    )
    .map_err(|_| ApiError::internal())
}

pub(crate) fn verify_totp(secret_bytes: &[u8], code: &str) -> bool {
    let Ok(totp) = make_totp(secret_bytes) else {
        return false;
    };
    totp.check_current(code).unwrap_or(false)
}

// ---------------------------------------------------------------------------
// Recovery codes
// ---------------------------------------------------------------------------

use crate::auth::password::{hash_password as hash_pw, verify_password as verify_pw};

fn generate_recovery_codes() -> Result<Vec<(String, String)>, ApiError> {
    // 8 random 10-char alphanumeric codes.
    let mut codes = Vec::with_capacity(8);
    for _ in 0..8 {
        let code = generate_code_string();
        let hash = hash_pw(&code).map_err(|_| ApiError::internal())?;
        codes.push((code, hash));
    }
    Ok(codes)
}

fn generate_code_string() -> String {
    use rand::Rng;
    const CHARS: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";
    let mut rng = rand::thread_rng();
    (0..10)
        .map(|_| CHARS[rng.gen_range(0..CHARS.len())] as char)
        .collect()
}

pub(crate) fn verify_recovery_code(hashes: &[String], code: &str) -> Option<usize> {
    for (i, h) in hashes.iter().enumerate() {
        if verify_pw(code, h).unwrap_or(false) {
            return Some(i);
        }
    }
    None
}

// ---------------------------------------------------------------------------
// DB helpers
// ---------------------------------------------------------------------------

async fn get_totp_state(db: &PgPool, user_id: Uuid) -> Result<(bool, Option<String>), sqlx::Error> {
    sqlx::query_as::<_, (bool, Option<String>)>(
        "SELECT totp_enabled, totp_secret_enc FROM users WHERE id = $1",
    )
    .bind(user_id)
    .fetch_one(db)
    .await
}

// ---------------------------------------------------------------------------
// Request / response types
// ---------------------------------------------------------------------------

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SetupResponse {
    /// Base32-encoded secret (shown once; user enters into authenticator app).
    pub secret_b32: String,
    /// otpauth:// URI for QR code generation.
    pub provisioning_uri: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EnableRequest {
    pub code: String,
    /// Plaintext secret returned from /setup (not stored until confirmed).
    pub secret_b32: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EnableResponse {
    pub recovery_codes: Vec<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DisableRequest {
    pub password: String,
    pub code: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TotpStatusResponse {
    pub enabled: bool,
}

// ---------------------------------------------------------------------------
// Handlers
// ---------------------------------------------------------------------------

/// Return TOTP status for the current user.
pub async fn status(
    State(state): State<AppState>,
    current: CurrentUser,
) -> Result<Json<TotpStatusResponse>, ApiError> {
    let (enabled, _) = get_totp_state(&state.db, current.user.id).await?;
    Ok(Json(TotpStatusResponse { enabled }))
}

/// Generate a new TOTP secret and provisioning URI.  The secret is NOT saved yet — the user
/// must confirm with a valid code via /enable.
pub async fn setup(
    State(_state): State<AppState>,
    current: CurrentUser,
) -> Result<Json<SetupResponse>, ApiError> {
    let secret = totp_rs::Secret::generate_secret();
    let secret_b32 = secret.to_encoded().to_string();

    // Build provisioning URI.
    let secret_bytes = secret.to_bytes().map_err(|_| ApiError::internal())?;
    let mut totp = make_totp(&secret_bytes)?;
    totp.account_name = current.user.email.clone();
    let provisioning_uri = totp.get_url();

    Ok(Json(SetupResponse {
        secret_b32,
        provisioning_uri,
    }))
}

/// Verify the user's first code and store the encrypted secret + recovery codes.
pub async fn enable(
    State(state): State<AppState>,
    current: CurrentUser,
    JsonBody(payload): JsonBody<EnableRequest>,
) -> Result<Json<EnableResponse>, ApiError> {
    // Decode and verify.
    let secret = totp_rs::Secret::Encoded(payload.secret_b32.clone());
    let secret_bytes = secret
        .to_bytes()
        .map_err(|_| ApiError::bad_request("invalid_secret", "Invalid TOTP secret."))?;

    if !verify_totp(&secret_bytes, &payload.code) {
        return Err(ApiError::bad_request(
            "invalid_code",
            "TOTP code is invalid or expired.",
        ));
    }

    // Check not already enabled.
    let (enabled, _) = get_totp_state(&state.db, current.user.id).await?;
    if enabled {
        return Err(ApiError::bad_request(
            "already_enabled",
            "2FA is already enabled.",
        ));
    }

    // Encrypt secret (AAD bound to the owning user).
    let token_enc = state
        .bank_keys
        .encrypt(&secret_bytes, encryption::Aad::totp_secret(current.user.id))?;

    // Generate recovery codes.
    let pairs = generate_recovery_codes()?;
    let plaintext_codes: Vec<String> = pairs.iter().map(|(c, _)| c.clone()).collect();
    let hashes: Vec<String> = pairs.into_iter().map(|(_, h)| h).collect();
    let hashes_json = serde_json::to_value(&hashes).map_err(|_| ApiError::internal())?;

    sqlx::query(
        "UPDATE users SET totp_secret_enc = $1, totp_enabled = TRUE, totp_recovery_codes = $2, updated_at = now() WHERE id = $3",
    )
    .bind(&token_enc)
    .bind(&hashes_json)
    .bind(current.user.id)
    .execute(&state.db)
    .await?;

    audit::record_best_effort(
        &state.db,
        AuditEntry::new("totp_enabled")
            .user(current.user.id)
            .household(current.household.id),
    )
    .await;

    Ok(Json(EnableResponse {
        recovery_codes: plaintext_codes,
    }))
}

/// Disable 2FA after verifying the user's password.
pub async fn disable(
    State(state): State<AppState>,
    current: CurrentUser,
    JsonBody(payload): JsonBody<DisableRequest>,
) -> Result<Json<TotpStatusResponse>, ApiError> {
    // Load current password hash and TOTP state.
    let row: (String, bool, Option<String>) = sqlx::query_as(
        "SELECT password_hash, totp_enabled, totp_secret_enc FROM users WHERE id = $1",
    )
    .bind(current.user.id)
    .fetch_one(&state.db)
    .await?;

    let (pw_hash, enabled, secret_enc) = row;

    if !enabled {
        return Err(ApiError::bad_request("not_enabled", "2FA is not enabled."));
    }

    // Verify password.
    if !verify_pw(&payload.password, &pw_hash).unwrap_or(false) {
        return Err(ApiError::bad_request(
            "invalid_password",
            "Password is incorrect.",
        ));
    }

    // Verify current TOTP code.
    if let Some(enc) = secret_enc {
        let secret_bytes = state
            .bank_keys
            .decrypt(&enc, encryption::Aad::totp_secret(current.user.id))?;
        if !verify_totp(&secret_bytes, &payload.code) {
            return Err(ApiError::bad_request(
                "invalid_code",
                "TOTP code is invalid.",
            ));
        }
    }

    sqlx::query(
        "UPDATE users SET totp_secret_enc = NULL, totp_enabled = FALSE, totp_recovery_codes = NULL, updated_at = now() WHERE id = $1",
    )
    .bind(current.user.id)
    .execute(&state.db)
    .await?;

    audit::record_best_effort(
        &state.db,
        AuditEntry::new("totp_disabled")
            .user(current.user.id)
            .household(current.household.id),
    )
    .await;

    Ok(Json(TotpStatusResponse { enabled: false }))
}
