use axum::{extract::FromRequestParts, http::request::Parts};
use chrono::{DateTime, Duration, Utc};
use sqlx::PgPool;
use subtle::ConstantTimeEq;
use uuid::Uuid;

use crate::{
    AppState,
    auth::{
        HouseholdRecord, Role, UserRecord,
        client::ClientInfo,
        session::{CSRF_COOKIE, SESSION_COOKIE, hash_token},
    },
    error::ApiError,
};

#[derive(Debug, Clone)]
pub struct CurrentUser {
    pub session_id: Uuid,
    pub user: UserRecord,
    pub household: HouseholdRecord,
    pub role: Role,
    pub client: ClientInfo,
}

#[derive(sqlx::FromRow)]
struct SessionRow {
    id: Uuid,
    user_id: Uuid,
    last_seen_at: DateTime<Utc>,
}

#[derive(sqlx::FromRow)]
struct MembershipAuthRow {
    id: Uuid,
    name: String,
    base_currency: String,
    country_code: Option<String>,
    role: String,
}

impl FromRequestParts<AppState> for CurrentUser {
    type Rejection = ApiError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let client = ClientInfo::from_request_parts(parts, state)
            .await
            .unwrap_or(ClientInfo {
                ip: std::net::IpAddr::V4(std::net::Ipv4Addr::LOCALHOST),
                user_agent: None,
            });

        let jar = axum_extra::extract::cookie::CookieJar::from_headers(&parts.headers);
        let token = jar
            .get(SESSION_COOKIE)
            .map(|cookie| cookie.value())
            .filter(|value| !value.is_empty())
            .ok_or_else(ApiError::unauthenticated)?;

        let session = sqlx::query_as::<_, SessionRow>(
            r#"
            SELECT id, user_id, last_seen_at
            FROM sessions
            WHERE token_hash = $1
              AND expires_at > now()
              AND last_seen_at > now() - interval '14 days'
            "#,
        )
        .bind(hash_token(token))
        .fetch_optional(&state.db)
        .await?
        .ok_or_else(ApiError::unauthenticated)?;

        let user = sqlx::query_as::<_, UserRecord>(
            r#"
            SELECT id, email, display_name, locale, timezone, currency
            FROM users
            WHERE id = $1
            "#,
        )
        .bind(session.user_id)
        .fetch_optional(&state.db)
        .await?
        .ok_or_else(ApiError::unauthenticated)?;

        let membership = sqlx::query_as::<_, MembershipAuthRow>(
            r#"
            SELECT h.id, h.name, h.base_currency, h.country_code, m.role
            FROM household_members m
            JOIN households h ON h.id = m.household_id
            WHERE m.user_id = $1
            ORDER BY m.joined_at ASC
            LIMIT 1
            "#,
        )
        .bind(user.id)
        .fetch_optional(&state.db)
        .await?
        .ok_or_else(ApiError::unauthenticated)?;

        let role = Role::from_db(&membership.role).ok_or_else(|| {
            tracing::error!(user_id = %user.id, "invalid role stored in household_members");
            ApiError::internal()
        })?;

        if Utc::now() - session.last_seen_at > Duration::hours(1)
            && let Err(error) = touch_session(&state.db, session.id).await
        {
            tracing::warn!(%error, "failed to update session last_seen_at");
        }

        Ok(Self {
            session_id: session.id,
            user,
            household: HouseholdRecord {
                id: membership.id,
                name: membership.name,
                base_currency: membership.base_currency,
                country_code: membership.country_code,
            },
            role,
            client,
        })
    }
}

async fn touch_session(pool: &PgPool, session_id: Uuid) -> Result<(), sqlx::Error> {
    sqlx::query(
        r#"
        UPDATE sessions
        SET last_seen_at = now()
        WHERE id = $1
          AND last_seen_at < now() - interval '1 hour'
        "#,
    )
    .bind(session_id)
    .execute(pool)
    .await?;
    Ok(())
}

/// Extractor that enforces the double-submit CSRF check. It is used only on
/// authenticated mutating handlers, so login/setup remain origin-checked but do
/// not require a token that does not exist yet.
pub struct CsrfVerified;

impl FromRequestParts<AppState> for CsrfVerified {
    type Rejection = ApiError;

    async fn from_request_parts(
        parts: &mut Parts,
        _state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let jar = axum_extra::extract::cookie::CookieJar::from_headers(&parts.headers);
        let cookie = jar
            .get(CSRF_COOKIE)
            .map(|cookie| cookie.value())
            .filter(|value| !value.is_empty())
            .ok_or_else(ApiError::csrf_invalid)?;

        let header = parts
            .headers
            .get("x-csrf-token")
            .and_then(|value| value.to_str().ok())
            .filter(|value| !value.is_empty())
            .ok_or_else(ApiError::csrf_invalid)?;

        if cookie.as_bytes().ct_eq(header.as_bytes()).unwrap_u8() != 1 {
            return Err(ApiError::csrf_invalid());
        }

        Ok(Self)
    }
}
