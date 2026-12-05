//! Public signup + email verification / password reset (M8).

use std::collections::BTreeMap;

use axum::{Json, extract::State, http::StatusCode, response::IntoResponse};
use serde::Deserialize;
use serde_json::{Value, json};
use uuid::Uuid;

use crate::{
    AppState,
    audit::{self, AuditEntry},
    auth::{
        self, AuthPayload, ClientInfo, Role, UserRecord,
        email_tokens::{self, PURPOSE_RESET_PASSWORD, PURPOSE_VERIFY_EMAIL},
        password as password_util,
        session::{self, set_auth_cookies},
    },
    error::ApiError,
    mail::OutboundEmail,
    rate_limit::Bucket,
    validation::{
        JsonBody, normalize_currency, normalize_email, validate_country_code, validate_currency,
        validate_display_name, validate_email, validate_household_name, validate_locale,
        validate_password, validate_timezone,
    },
};

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SignupRequest {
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
pub struct TokenRequest {
    pub token: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ForgotPasswordRequest {
    pub email: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ResetPasswordRequest {
    pub token: String,
    pub password: String,
}

pub async fn signup(
    State(state): State<AppState>,
    client: ClientInfo,
    JsonBody(payload): JsonBody<SignupRequest>,
) -> Result<impl IntoResponse, ApiError> {
    if !state.config.enable_public_signup {
        return Err(ApiError::new(
            StatusCode::FORBIDDEN,
            "public_signup_disabled",
            "Public signup is not enabled on this server.",
        ));
    }

    if let Err(retry_after) = state.rate_limiter.check(Bucket::Signup, client.ip) {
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

    let password_hash = hash_password_async(payload.password.clone()).await?;

    let mut transaction = state.db.begin().await?;

    let email_taken: bool =
        sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM users WHERE email = $1)")
            .bind(&email)
            .fetch_one(&mut *transaction)
            .await?;
    if email_taken {
        let mut fields = BTreeMap::new();
        fields.insert(
            "email",
            "An account with this email already exists.".to_owned(),
        );
        return Err(ApiError::validation(fields));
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

    let verify = email_tokens::issue(&mut transaction, user.id, PURPOSE_VERIFY_EMAIL).await?;

    let created_session = session::create_session_in_tx(
        &mut transaction,
        user.id,
        &client.ip.to_string(),
        client.user_agent.as_deref(),
    )
    .await?;

    audit::record_in_tx(
        &mut transaction,
        AuditEntry::new("signup_completed")
            .user(user.id)
            .household(household.id)
            .entity("user", user.id)
            .metadata(json!({
                "countryCode": country_code,
                "baseCurrency": base_currency,
            })),
    )
    .await?;

    transaction.commit().await?;

    let verify_url = format!(
        "{}/verify-email?token={}",
        state.config.app_origin, verify.plaintext
    );
    let _ = state
        .mailer
        .send(OutboundEmail {
            to: email.clone(),
            subject: "Verify your Expenser email".to_owned(),
            body_text: format!(
                "Welcome to Expenser.\n\nConfirm your email:\n{verify_url}\n\nIf you did not sign up, ignore this message.\n"
            ),
        })
        .await;

    let csrf_token = session::generate_csrf_token();
    let jar = set_auth_cookies(&state.config, &created_session.token, &csrf_token);
    let payload = AuthPayload {
        user,
        household,
        role: Role::Owner,
    };

    Ok((StatusCode::CREATED, jar, Json(payload)))
}

pub async fn verify_email(
    State(state): State<AppState>,
    client: ClientInfo,
    JsonBody(payload): JsonBody<TokenRequest>,
) -> Result<Json<Value>, ApiError> {
    if let Err(retry_after) = state.rate_limiter.check(Bucket::PasswordReset, client.ip) {
        return Err(ApiError::rate_limited(retry_after));
    }

    let user_id = email_tokens::consume(&state.db, PURPOSE_VERIFY_EMAIL, &payload.token).await?;
    sqlx::query(
        r#"
        UPDATE users
        SET email_verified_at = COALESCE(email_verified_at, now()),
            updated_at = now()
        WHERE id = $1
        "#,
    )
    .bind(user_id)
    .execute(&state.db)
    .await?;

    Ok(Json(json!({ "ok": true })))
}

pub async fn forgot_password(
    State(state): State<AppState>,
    client: ClientInfo,
    JsonBody(payload): JsonBody<ForgotPasswordRequest>,
) -> Result<Json<Value>, ApiError> {
    if let Err(retry_after) = state.rate_limiter.check(Bucket::PasswordReset, client.ip) {
        return Err(ApiError::rate_limited(retry_after));
    }

    let email = normalize_email(&payload.email);
    // Always return the same envelope — no email enumeration.
    let generic = Json(json!({
        "ok": true,
        "message": "If an account exists for that email, reset instructions were sent."
    }));

    let user_id: Option<Uuid> = sqlx::query_scalar("SELECT id FROM users WHERE email = $1")
        .bind(&email)
        .fetch_optional(&state.db)
        .await?;

    let Some(user_id) = user_id else {
        return Ok(generic);
    };

    let mut transaction = state.db.begin().await?;
    let issued = email_tokens::issue(&mut transaction, user_id, PURPOSE_RESET_PASSWORD).await?;
    transaction.commit().await?;

    let reset_url = format!(
        "{}/reset-password?token={}",
        state.config.app_origin, issued.plaintext
    );
    let _ = state
        .mailer
        .send(OutboundEmail {
            to: email,
            subject: "Reset your Expenser password".to_owned(),
            body_text: format!(
                "Reset your password using this link (expires in 1 hour):\n{reset_url}\n\nIf you did not request this, ignore this message.\n"
            ),
        })
        .await;

    Ok(generic)
}

pub async fn reset_password(
    State(state): State<AppState>,
    client: ClientInfo,
    JsonBody(payload): JsonBody<ResetPasswordRequest>,
) -> Result<Json<Value>, ApiError> {
    if let Err(retry_after) = state.rate_limiter.check(Bucket::PasswordReset, client.ip) {
        return Err(ApiError::rate_limited(retry_after));
    }

    let password = payload.password;
    if let Err(message) = validate_password(&password, "", "") {
        let mut fields = BTreeMap::new();
        fields.insert("password", message.to_owned());
        return Err(ApiError::validation(fields));
    }

    let user_id = email_tokens::consume(&state.db, PURPOSE_RESET_PASSWORD, &payload.token).await?;
    let password_hash = hash_password_async(password).await?;

    let mut transaction = state.db.begin().await?;
    sqlx::query(
        r#"
        UPDATE users
        SET password_hash = $2, updated_at = now()
        WHERE id = $1
        "#,
    )
    .bind(user_id)
    .bind(&password_hash)
    .execute(&mut *transaction)
    .await?;

    // Revoke all sessions after a password reset.
    sqlx::query("DELETE FROM sessions WHERE user_id = $1")
        .bind(user_id)
        .execute(&mut *transaction)
        .await?;

    audit::record_in_tx(
        &mut transaction,
        AuditEntry::new("password_reset_completed")
            .user(user_id)
            .entity("user", user_id),
    )
    .await?;

    transaction.commit().await?;

    Ok(Json(json!({ "ok": true })))
}

async fn hash_password_async(password: String) -> Result<String, ApiError> {
    tokio::task::spawn_blocking(move || password_util::hash_password(&password))
        .await
        .map_err(|_| ApiError::internal())?
        .map_err(|_| ApiError::internal())
}
