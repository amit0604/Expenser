use std::{collections::BTreeMap, sync::OnceLock};

use axum::{
    Json,
    extract::{Path, State},
    http::StatusCode,
    response::IntoResponse,
};
use axum_extra::extract::cookie::CookieJar;
use serde::Deserialize;
use serde_json::{Value, json};
use uuid::Uuid;

use crate::{
    AppState,
    audit::{self, AuditEntry},
    auth::{
        self, AuthPayload, ClientInfo, CsrfVerified, CurrentUser, Role, UserRecord,
        password as password_util,
        session::{self, clear_auth_cookies, set_auth_cookies},
    },
    error::ApiError,
    rate_limit::Bucket,
    validation::{
        JsonBody, normalize_currency, normalize_email, validate_country_code, validate_currency,
        validate_display_name, validate_email, validate_household_name, validate_locale,
        validate_password, validate_timezone,
    },
};

/// Constant key for `pg_advisory_xact_lock`. PostgreSQL rejects concurrent
/// setup transactions until the first one commits.
const SETUP_ADVISORY_LOCK: i64 = 0x4558_504d_3101;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SetupRequest {
    pub display_name: String,
    pub email: String,
    pub password: String,
    pub household_name: String,
    pub country_code: String,
    pub base_currency: String,
    pub locale: String,
    pub timezone: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LoginRequest {
    pub email: String,
    pub password: String,
    /// Required when the account has TOTP enabled.
    pub totp_code: Option<String>,
    /// Single-use recovery code alternative to `totp_code`.
    pub recovery_code: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProfileUpdateRequest {
    pub display_name: Option<String>,
    pub locale: Option<String>,
    pub timezone: Option<String>,
    pub currency: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HouseholdUpdateRequest {
    pub name: Option<String>,
    pub base_currency: Option<String>,
    pub country_code: Option<String>,
}

#[derive(sqlx::FromRow)]
struct LoginUserRow {
    id: Uuid,
    email: String,
    password_hash: String,
    display_name: String,
    locale: String,
    timezone: String,
    currency: String,
    totp_enabled: bool,
    totp_secret_enc: Option<String>,
    totp_recovery_codes: Option<serde_json::Value>,
}

pub async fn setup_status(State(state): State<AppState>) -> Result<Json<Value>, ApiError> {
    let exists: bool = sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM users)")
        .fetch_one(&state.db)
        .await?;

    Ok(Json(json!({
        "needsSetup": !exists,
        "publicSignupEnabled": state.config.enable_public_signup,
    })))
}

pub async fn setup(
    State(state): State<AppState>,
    client: ClientInfo,
    JsonBody(payload): JsonBody<SetupRequest>,
) -> Result<impl IntoResponse, ApiError> {
    if let Err(retry_after) = state.rate_limiter.check(Bucket::Setup, client.ip) {
        return Err(ApiError::rate_limited(retry_after));
    }

    let display_name = payload.display_name.trim().to_owned();
    let email = normalize_email(&payload.email);
    let household_name = payload.household_name.trim().to_owned();
    let country_code = payload.country_code.trim().to_uppercase();
    let base_currency = normalize_currency(&payload.base_currency);
    let locale = payload.locale.trim().to_owned();
    let timezone = payload.timezone.trim().to_owned();

    let mut fields: BTreeMap<&'static str, String> = BTreeMap::new();
    if let Err(message) = validate_display_name(&display_name) {
        fields.insert("displayName", message.to_owned());
    }
    if let Err(message) = validate_email(&email) {
        fields.insert("email", message.to_owned());
    }
    if let Err(message) = validate_password(&payload.password, &email, &display_name) {
        fields.insert("password", message.to_owned());
    }
    if let Err(message) = validate_household_name(&household_name) {
        fields.insert("householdName", message.to_owned());
    }
    if let Err(message) = validate_country_code(&country_code) {
        fields.insert("countryCode", message.to_owned());
    }
    if let Err(message) = validate_currency(&base_currency) {
        fields.insert("baseCurrency", message.to_owned());
    }
    if let Err(message) = validate_locale(&locale) {
        fields.insert("locale", message.to_owned());
    }
    if let Err(message) = validate_timezone(&timezone) {
        fields.insert("timezone", message.to_owned());
    }
    if !fields.is_empty() {
        return Err(ApiError::validation(fields));
    }

    let password_hash = hash_password_async(payload.password).await?;

    let mut transaction = state.db.begin().await?;
    sqlx::query("SELECT pg_advisory_xact_lock($1)")
        .bind(SETUP_ADVISORY_LOCK)
        .execute(&mut *transaction)
        .await?;

    let already_set_up: bool = sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM users)")
        .fetch_one(&mut *transaction)
        .await?;
    if already_set_up {
        return Err(ApiError::setup_already_complete());
    }

    let user = sqlx::query_as::<_, UserRecord>(
        r#"
        INSERT INTO users (email, password_hash, display_name, locale, timezone, currency)
        VALUES ($1, $2, $3, $4, $5, $6)
        RETURNING id, email, display_name, locale, timezone, currency
        "#,
    )
    .bind(&email)
    .bind(&password_hash)
    .bind(&display_name)
    .bind(&locale)
    .bind(&timezone)
    .bind(&base_currency)
    .fetch_one(&mut *transaction)
    .await?;

    let household = sqlx::query_as::<_, auth::HouseholdRecord>(
        r#"
        INSERT INTO households (name, base_currency, country_code)
        VALUES ($1, $2, $3)
        RETURNING id, name, base_currency, country_code
        "#,
    )
    .bind(&household_name)
    .bind(&base_currency)
    .bind(&country_code)
    .fetch_one(&mut *transaction)
    .await?;

    sqlx::query(
        r#"
        INSERT INTO household_members (household_id, user_id, role)
        VALUES ($1, $2, 'owner')
        "#,
    )
    .bind(household.id)
    .bind(user.id)
    .execute(&mut *transaction)
    .await?;

    let created_session = session::create_session_in_tx(
        &mut transaction,
        user.id,
        &client.ip.to_string(),
        client.user_agent.as_deref(),
    )
    .await?;

    audit::record_in_tx(
        &mut transaction,
        AuditEntry::new("setup_completed")
            .user(user.id)
            .household(household.id)
            .entity("user", user.id)
            .metadata(merge_metadata(
                client.audit_metadata(),
                json!({
                    "countryCode": country_code,
                    "baseCurrency": base_currency,
                }),
            )),
    )
    .await?;

    transaction.commit().await?;

    let csrf_token = session::generate_csrf_token();
    let jar = set_auth_cookies(&state.config, &created_session.token, &csrf_token);
    let payload = AuthPayload {
        user,
        household,
        role: Role::Owner,
    };

    Ok((StatusCode::CREATED, jar, Json(payload)))
}

pub async fn login(
    State(state): State<AppState>,
    client: ClientInfo,
    JsonBody(payload): JsonBody<LoginRequest>,
) -> Result<impl IntoResponse, ApiError> {
    if let Err(retry_after) = state.rate_limiter.check(Bucket::Login, client.ip) {
        return Err(ApiError::rate_limited(retry_after));
    }

    let email = normalize_email(&payload.email);
    let user = sqlx::query_as::<_, LoginUserRow>(
        r#"
        SELECT id, email, password_hash, display_name, locale, timezone, currency,
               totp_enabled, totp_secret_enc, totp_recovery_codes
        FROM users
        WHERE email = $1
        "#,
    )
    .bind(&email)
    .fetch_optional(&state.db)
    .await?;

    let password_matches = match user.as_ref() {
        Some(user) => {
            let hash = user.password_hash.clone();
            let password = payload.password.clone();
            verify_password_async(password, hash).await?
        }
        None => {
            // Keep the failure path roughly as expensive as a real check so the
            // response time does not reveal whether the email exists.
            let password = payload.password.clone();
            tokio::task::spawn_blocking(move || verify_dummy_password(&password))
                .await
                .map_err(|error| {
                    tracing::error!(%error, "dummy password verification task failed");
                    ApiError::internal()
                })?;
            false
        }
    };

    if !password_matches {
        let mut entry = AuditEntry::new("login_failed").metadata(merge_metadata(
            client.audit_metadata(),
            json!({ "reason": "invalid_credentials", "email": email }),
        ));
        if let Some(user) = user.as_ref() {
            entry = entry.user(user.id);
        }
        audit::record_best_effort(&state.db, entry).await;
        return Err(ApiError::invalid_credentials());
    }

    let Some(login_user) = user else {
        // Unreachable: `password_matches` is only true when a user was found.
        return Err(ApiError::invalid_credentials());
    };

    let Some(membership) = auth::fetch_membership(&state.db, login_user.id).await? else {
        tracing::warn!(user_id = %login_user.id, "login succeeded but user has no household");
        audit::record_best_effort(
            &state.db,
            AuditEntry::new("login_failed")
                .user(login_user.id)
                .metadata(merge_metadata(
                    client.audit_metadata(),
                    json!({ "reason": "no_household" }),
                )),
        )
        .await;
        return Err(ApiError::forbidden());
    };
    let Some((household, role)) = membership.into_parts() else {
        tracing::error!(user_id = %login_user.id, "invalid role stored in household_members");
        return Err(ApiError::internal());
    };

    if login_user.totp_enabled {
        if let Err(retry_after) = state.rate_limiter.check(Bucket::Totp, client.ip) {
            return Err(ApiError::rate_limited(retry_after));
        }

        let totp_code = payload
            .totp_code
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty());
        let recovery_code = payload
            .recovery_code
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty());

        if totp_code.is_none() && recovery_code.is_none() {
            return Err(ApiError::totp_required());
        }

        let mut totp_ok = false;
        if let Some(code) = totp_code {
            let Some(secret_enc) = login_user.totp_secret_enc.as_deref() else {
                return Err(ApiError::internal());
            };
            let secret_bytes = state.bank_keys.decrypt(
                secret_enc,
                crate::bank_sync::encryption::Aad::totp_secret(login_user.id),
            )?;
            totp_ok = crate::totp::routes::verify_totp(&secret_bytes, code);
        }

        let mut used_recovery_index: Option<usize> = None;
        if !totp_ok && let Some(code) = recovery_code {
            let hashes: Vec<String> = login_user
                .totp_recovery_codes
                .as_ref()
                .and_then(|value| serde_json::from_value(value.clone()).ok())
                .unwrap_or_default();
            used_recovery_index = crate::totp::routes::verify_recovery_code(&hashes, code);
            totp_ok = used_recovery_index.is_some();
        }

        if !totp_ok {
            audit::record_best_effort(
                &state.db,
                AuditEntry::new("login_failed")
                    .user(login_user.id)
                    .metadata(merge_metadata(
                        client.audit_metadata(),
                        json!({ "reason": "invalid_totp" }),
                    )),
            )
            .await;
            return Err(ApiError::bad_request(
                "invalid_totp",
                "TOTP or recovery code is invalid.",
            ));
        }

        if let Some(index) = used_recovery_index {
            let mut hashes: Vec<String> = login_user
                .totp_recovery_codes
                .as_ref()
                .and_then(|value| serde_json::from_value(value.clone()).ok())
                .unwrap_or_default();
            if index < hashes.len() {
                hashes.remove(index);
                let hashes_json =
                    serde_json::to_value(&hashes).map_err(|_| ApiError::internal())?;
                sqlx::query(
                    "UPDATE users SET totp_recovery_codes = $1, updated_at = now() WHERE id = $2",
                )
                .bind(hashes_json)
                .bind(login_user.id)
                .execute(&state.db)
                .await?;
            }
        }
    }

    let mut transaction = state.db.begin().await?;
    let created_session = session::create_session_in_tx(
        &mut transaction,
        login_user.id,
        &client.ip.to_string(),
        client.user_agent.as_deref(),
    )
    .await?;
    audit::record_in_tx(
        &mut transaction,
        AuditEntry::new("login_succeeded")
            .user(login_user.id)
            .household(household.id)
            .entity("user", login_user.id)
            .metadata(client.audit_metadata()),
    )
    .await?;
    transaction.commit().await?;

    let user = UserRecord {
        id: login_user.id,
        email: login_user.email,
        display_name: login_user.display_name,
        locale: login_user.locale,
        timezone: login_user.timezone,
        currency: login_user.currency,
    };
    let csrf_token = session::generate_csrf_token();
    let jar = set_auth_cookies(&state.config, &created_session.token, &csrf_token);

    Ok((
        StatusCode::OK,
        jar,
        Json(AuthPayload {
            user,
            household,
            role,
        }),
    ))
}

pub async fn me(
    State(state): State<AppState>,
    current: CurrentUser,
    jar: CookieJar,
) -> Result<impl IntoResponse, ApiError> {
    let jar = if jar.get(session::CSRF_COOKIE).is_none() {
        session::refreshed_csrf_jar(&state.config, jar, &session::generate_csrf_token())
    } else {
        jar
    };

    Ok((
        jar,
        Json(AuthPayload {
            user: current.user,
            household: current.household,
            role: current.role,
        }),
    ))
}

pub async fn logout(
    State(state): State<AppState>,
    current: CurrentUser,
    _csrf: CsrfVerified,
) -> Result<impl IntoResponse, ApiError> {
    let mut transaction = state.db.begin().await?;
    sqlx::query("DELETE FROM sessions WHERE id = $1")
        .bind(current.session_id)
        .execute(&mut *transaction)
        .await?;
    audit::record_in_tx(
        &mut transaction,
        AuditEntry::new("logout")
            .user(current.user.id)
            .household(current.household.id)
            .entity("session", current.session_id)
            .metadata(current.client.audit_metadata()),
    )
    .await?;
    transaction.commit().await?;

    Ok((StatusCode::NO_CONTENT, clear_auth_cookies(&state.config)))
}

pub async fn logout_all(
    State(state): State<AppState>,
    current: CurrentUser,
    _csrf: CsrfVerified,
) -> Result<impl IntoResponse, ApiError> {
    let mut transaction = state.db.begin().await?;
    sqlx::query("DELETE FROM sessions WHERE user_id = $1")
        .bind(current.user.id)
        .execute(&mut *transaction)
        .await?;
    audit::record_in_tx(
        &mut transaction,
        AuditEntry::new("logout_all")
            .user(current.user.id)
            .household(current.household.id)
            .entity("user", current.user.id)
            .metadata(current.client.audit_metadata()),
    )
    .await?;
    transaction.commit().await?;

    Ok((StatusCode::NO_CONTENT, clear_auth_cookies(&state.config)))
}

/// List the caller's active sessions (no raw tokens).
pub async fn list_sessions(
    State(state): State<AppState>,
    current: CurrentUser,
) -> Result<Json<Vec<session::SessionView>>, ApiError> {
    let sessions =
        session::list_sessions_for_user(&state.db, current.user.id, current.session_id).await?;
    Ok(Json(sessions))
}

/// Revoke one of the caller's sessions. Revoking the current session logs out.
pub async fn revoke_session(
    State(state): State<AppState>,
    current: CurrentUser,
    _csrf: CsrfVerified,
    Path(session_id): Path<Uuid>,
) -> Result<impl IntoResponse, ApiError> {
    if let Err(retry_after) = state
        .rate_limiter
        .check(Bucket::SessionRevoke, current.client.ip)
    {
        return Err(ApiError::rate_limited(retry_after));
    }

    let removed = session::revoke_owned_session(&state.db, current.user.id, session_id).await?;
    if !removed {
        // Same response for missing vs foreign — do not leak session existence.
        return Err(ApiError::not_found());
    }

    audit::record_best_effort(
        &state.db,
        AuditEntry::new("session_revoked")
            .user(current.user.id)
            .household(current.household.id)
            .entity("session", session_id)
            .metadata(current.client.audit_metadata()),
    )
    .await;

    if session_id == current.session_id {
        Ok((StatusCode::NO_CONTENT, clear_auth_cookies(&state.config)).into_response())
    } else {
        Ok(StatusCode::NO_CONTENT.into_response())
    }
}

/// Revoke every session except the current one.
pub async fn revoke_other_sessions(
    State(state): State<AppState>,
    current: CurrentUser,
    _csrf: CsrfVerified,
) -> Result<StatusCode, ApiError> {
    if let Err(retry_after) = state
        .rate_limiter
        .check(Bucket::SessionRevoke, current.client.ip)
    {
        return Err(ApiError::rate_limited(retry_after));
    }

    let removed =
        session::revoke_other_sessions(&state.db, current.user.id, current.session_id).await?;

    audit::record_best_effort(
        &state.db,
        AuditEntry::new("session_revoke_others")
            .user(current.user.id)
            .household(current.household.id)
            .entity("user", current.user.id)
            .metadata(json!({ "removed": removed })),
    )
    .await;

    Ok(StatusCode::NO_CONTENT)
}

pub async fn update_me(
    State(state): State<AppState>,
    current: CurrentUser,
    _csrf: CsrfVerified,
    JsonBody(payload): JsonBody<ProfileUpdateRequest>,
) -> Result<Json<AuthPayload>, ApiError> {
    let display_name = payload.display_name.map(|value| value.trim().to_owned());
    let locale = payload.locale.map(|value| value.trim().to_owned());
    let timezone = payload.timezone.map(|value| value.trim().to_owned());
    let currency = payload.currency.map(|value| normalize_currency(&value));

    if display_name.is_none() && locale.is_none() && timezone.is_none() && currency.is_none() {
        return Err(ApiError::bad_request(
            "no_changes",
            "Provide at least one profile field to update.",
        ));
    }

    let mut fields: BTreeMap<&'static str, String> = BTreeMap::new();
    if let Some(value) = &display_name
        && let Err(message) = validate_display_name(value)
    {
        fields.insert("displayName", message.to_owned());
    }
    if let Some(value) = &locale
        && let Err(message) = validate_locale(value)
    {
        fields.insert("locale", message.to_owned());
    }
    if let Some(value) = &timezone
        && let Err(message) = validate_timezone(value)
    {
        fields.insert("timezone", message.to_owned());
    }
    if let Some(value) = &currency
        && let Err(message) = validate_currency(value)
    {
        fields.insert("currency", message.to_owned());
    }
    if !fields.is_empty() {
        return Err(ApiError::validation(fields));
    }

    let changed_fields = [
        display_name.as_ref().map(|_| "displayName"),
        locale.as_ref().map(|_| "locale"),
        timezone.as_ref().map(|_| "timezone"),
        currency.as_ref().map(|_| "currency"),
    ]
    .into_iter()
    .flatten()
    .collect::<Vec<_>>();

    let mut transaction = state.db.begin().await?;
    crate::households::repository::update_user(
        &mut transaction,
        current.user.id,
        display_name,
        locale,
        timezone,
        currency,
    )
    .await?;
    audit::record_in_tx(
        &mut transaction,
        AuditEntry::new("profile_updated")
            .user(current.user.id)
            .household(current.household.id)
            .entity("user", current.user.id)
            .metadata(merge_metadata(
                current.client.audit_metadata(),
                json!({ "fields": changed_fields }),
            )),
    )
    .await?;
    transaction.commit().await?;

    let payload = auth::load_auth_payload(&state.db, current.user.id)
        .await?
        .ok_or_else(ApiError::internal)?;
    Ok(Json(payload))
}

pub async fn update_household(
    State(state): State<AppState>,
    current: CurrentUser,
    _csrf: CsrfVerified,
    JsonBody(payload): JsonBody<HouseholdUpdateRequest>,
) -> Result<Json<AuthPayload>, ApiError> {
    if !current.role.can_manage_household() {
        return Err(ApiError::forbidden());
    }

    let name = payload.name.map(|value| value.trim().to_owned());
    let base_currency = payload
        .base_currency
        .map(|value| normalize_currency(&value));
    let country_code = payload
        .country_code
        .map(|value| value.trim().to_uppercase());

    if name.is_none() && base_currency.is_none() && country_code.is_none() {
        return Err(ApiError::bad_request(
            "no_changes",
            "Provide at least one household field to update.",
        ));
    }

    let mut fields: BTreeMap<&'static str, String> = BTreeMap::new();
    if let Some(value) = &name
        && let Err(message) = validate_household_name(value)
    {
        fields.insert("name", message.to_owned());
    }
    if let Some(value) = &base_currency
        && let Err(message) = validate_currency(value)
    {
        fields.insert("baseCurrency", message.to_owned());
    }
    if let Some(value) = &country_code
        && let Err(message) = validate_country_code(value)
    {
        fields.insert("countryCode", message.to_owned());
    }
    if !fields.is_empty() {
        return Err(ApiError::validation(fields));
    }

    let changed_fields = [
        name.as_ref().map(|_| "name"),
        base_currency.as_ref().map(|_| "baseCurrency"),
        country_code.as_ref().map(|_| "countryCode"),
    ]
    .into_iter()
    .flatten()
    .collect::<Vec<_>>();

    let mut transaction = state.db.begin().await?;
    crate::households::repository::update_household(
        &mut transaction,
        current.household.id,
        name,
        base_currency,
        country_code,
    )
    .await?;
    audit::record_in_tx(
        &mut transaction,
        AuditEntry::new("household_updated")
            .user(current.user.id)
            .household(current.household.id)
            .entity("household", current.household.id)
            .metadata(merge_metadata(
                current.client.audit_metadata(),
                json!({ "fields": changed_fields }),
            )),
    )
    .await?;
    transaction.commit().await?;

    let payload = auth::load_auth_payload(&state.db, current.user.id)
        .await?
        .ok_or_else(ApiError::internal)?;
    Ok(Json(payload))
}

async fn hash_password_async(password: String) -> Result<String, ApiError> {
    tokio::task::spawn_blocking(move || password_util::hash_password(&password))
        .await
        .map_err(|error| {
            tracing::error!(%error, "password hashing task failed");
            ApiError::internal()
        })?
        .map_err(|error| {
            tracing::error!(%error, "password hashing failed");
            ApiError::internal()
        })
}

async fn verify_password_async(password: String, hash: String) -> Result<bool, ApiError> {
    let result =
        tokio::task::spawn_blocking(move || password_util::verify_password(&password, &hash))
            .await
            .map_err(|error| {
                tracing::error!(%error, "password verification task failed");
                ApiError::internal()
            })?;

    match result {
        Ok(matches) => Ok(matches),
        Err(error) => {
            tracing::warn!(%error, "stored password hash could not be parsed");
            Ok(false)
        }
    }
}

fn verify_dummy_password(password: &str) {
    static DUMMY_HASH: OnceLock<Option<String>> = OnceLock::new();
    if let Some(hash) = DUMMY_HASH
        .get_or_init(|| password_util::hash_password("expenser-dummy-password-not-a-secret").ok())
    {
        let _ = password_util::verify_password(password, hash);
    }
}

fn merge_metadata(base: Value, extra: Value) -> Value {
    let mut merged = match base {
        Value::Object(map) => map,
        _ => serde_json::Map::new(),
    };
    if let Value::Object(extra) = extra {
        for (key, value) in extra {
            merged.insert(key, value);
        }
    }
    Value::Object(merged)
}
