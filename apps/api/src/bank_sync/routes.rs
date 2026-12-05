//! Bank sync HTTP handlers.
//!
//! Routes:
//!   GET    /api/bank-sync/connections          — list my connections
//!   GET    /api/bank-sync/connections/:id/jobs — sync history for a connection
//!   POST   /api/bank-sync/link                 — start OAuth flow (returns redirect URL)
//!   POST   /api/bank-sync/connect              — exchange OAuth code → create connection
//!   POST   /api/bank-sync/connections/:id/sync — trigger manual sync now
//!   DELETE /api/bank-sync/connections/:id      — revoke/disconnect

use axum::{
    Json,
    extract::{Path, State},
    http::StatusCode,
    response::IntoResponse,
};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::{
    encryption, oauth_state,
    provider::{BankProvider as _, StubProvider, TokenBundle},
    repository,
    salt_edge::SaltEdgeProvider,
};
use crate::{
    AppState,
    audit::{self, AuditEntry},
    auth::CurrentUser,
    config::Config,
    error::ApiError,
    validation::JsonBody,
};

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

/// Dispatch helper — returns a concrete enum variant so we avoid dyn-trait
/// issues with async methods.
enum Provider {
    Stub(StubProvider),
    SaltEdge(SaltEdgeProvider),
}

const PROVIDER_ERROR_MESSAGE: &str =
    "The bank provider could not complete the request. Try again later.";
const SYNC_ERROR_MESSAGE: &str = "The bank provider could not complete the sync. Try again later.";

/// Provider errors may contain upstream response bodies, account identifiers,
/// or transport details. Log the failure server-side; clients get a stable,
/// non-sensitive envelope.
fn provider_failure(operation: &'static str, error: &str) -> ApiError {
    tracing::warn!(operation, error = %error, "bank provider request failed");
    ApiError::bad_request("provider_error", PROVIDER_ERROR_MESSAGE)
}

impl Provider {
    fn new(name: &str, config: &Config, household_id: Uuid) -> Result<Self, ApiError> {
        match name {
            "stub" if config.enable_demo_bank_provider => Ok(Self::Stub(StubProvider)),
            "stub" => Err(ApiError::bad_request(
                "provider_disabled",
                "The demo bank provider is disabled.",
            )),
            "saltedge" => {
                let Some(creds) = config.salt_edge.clone() else {
                    return Err(ApiError::bad_request(
                        "provider_not_configured",
                        "Salt Edge is not configured. Set SALT_EDGE_APP_ID and SALT_EDGE_SECRET.",
                    ));
                };
                Ok(Self::SaltEdge(SaltEdgeProvider::new(creds, household_id)))
            }
            _ => Err(ApiError::bad_request(
                "unknown_provider",
                "Unknown bank provider.",
            )),
        }
    }

    async fn link_url(&self, redirect_uri: &str, state: &str) -> Result<String, String> {
        match self {
            Self::Stub(p) => p.link_url(redirect_uri, state).await,
            Self::SaltEdge(p) => p.link_url(redirect_uri, state).await,
        }
    }

    async fn exchange_code(
        &self,
        code: &str,
        state: &str,
        redirect_uri: &str,
    ) -> Result<TokenBundle, String> {
        match self {
            Self::Stub(p) => p.exchange_code(code, state, redirect_uri).await,
            Self::SaltEdge(p) => p.exchange_code(code, state, redirect_uri).await,
        }
    }

    async fn sync(
        &self,
        token_bundle: &TokenBundle,
        cursor: Option<&str>,
    ) -> Result<(Vec<super::provider::ProviderTransaction>, String), String> {
        match self {
            Self::Stub(p) => p.sync(token_bundle, cursor).await,
            Self::SaltEdge(p) => p.sync(token_bundle, cursor).await,
        }
    }

    async fn revoke(&self, token_bundle: &TokenBundle) -> Result<(), String> {
        match self {
            Self::Stub(p) => p.revoke(token_bundle).await,
            Self::SaltEdge(p) => p.revoke(token_bundle).await,
        }
    }
}

/// Bind an OAuth state to the authenticated session, never to request input.
fn binding<'a>(current: &CurrentUser, provider: &'a str) -> oauth_state::StateBinding<'a> {
    oauth_state::StateBinding {
        session_id: current.session_id,
        user_id: current.user.id,
        household_id: current.household.id,
        provider,
    }
}

fn redirect_uri(state: &AppState) -> String {
    format!("{}/api/bank-sync/callback", state.config.base_url)
}

// ---------------------------------------------------------------------------
// Request / response types
// ---------------------------------------------------------------------------

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LinkRequest {
    pub provider: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LinkResponse {
    pub redirect_url: String,
    pub state: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConnectRequest {
    pub provider: String,
    pub code: String,
    pub state: String,
}

// ---------------------------------------------------------------------------
// Handlers
// ---------------------------------------------------------------------------

/// List the caller's bank connections.
pub async fn list_connections(
    State(state): State<AppState>,
    current: CurrentUser,
) -> Result<Json<Vec<repository::BankConnectionView>>, ApiError> {
    let rows =
        repository::list_connections(&state.db, current.household.id, current.user.id).await?;
    Ok(Json(
        rows.into_iter()
            .map(repository::BankConnectionView::from)
            .collect(),
    ))
}

/// Get sync job history for one connection.
pub async fn list_sync_jobs(
    State(state): State<AppState>,
    current: CurrentUser,
    Path(connection_id): Path<Uuid>,
) -> Result<Json<Vec<repository::SyncJobView>>, ApiError> {
    // Verify ownership.
    let conn = repository::get_connection(
        &state.db,
        connection_id,
        current.household.id,
        current.user.id,
    )
    .await?
    .ok_or_else(ApiError::not_found)?;

    let jobs = repository::list_sync_jobs(&state.db, conn.id, current.household.id).await?;
    Ok(Json(
        jobs.into_iter()
            .map(repository::SyncJobView::from)
            .collect(),
    ))
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderInfo {
    pub id: String,
    pub label: String,
    pub kind: String,
    pub countries: Vec<String>,
    pub requires_redirect: bool,
}

/// List bank providers available in this deployment.
pub async fn list_providers(
    State(state): State<AppState>,
    _current: CurrentUser,
) -> Result<Json<Vec<ProviderInfo>>, ApiError> {
    let mut out = Vec::new();
    if state.config.enable_demo_bank_provider {
        out.push(ProviderInfo {
            id: "stub".into(),
            label: "Demo bank (fake data)".into(),
            kind: "demo".into(),
            countries: vec!["*".into()],
            requires_redirect: false,
        });
    }
    if state.config.salt_edge_enabled() {
        out.push(ProviderInfo {
            id: "saltedge".into(),
            label: "Salt Edge (Israel)".into(),
            kind: "aggregator".into(),
            countries: vec![state.config.bank_primary_country.clone()],
            requires_redirect: true,
        });
    }
    Ok(Json(out))
}

/// Salt Edge / OAuth return landing. Forwards connection id + state to the SPA.
pub async fn oauth_callback(
    axum::extract::Query(query): axum::extract::Query<std::collections::HashMap<String, String>>,
    State(state): State<AppState>,
) -> axum::response::Redirect {
    let mut target = format!("{}/bank-sync", state.config.app_origin);
    let mut params = vec![];
    if let Some(state_val) = query.get("state") {
        params.push(format!("state={}", urlencoding_path(state_val)));
    }
    // Salt Edge may return connection_id; map it to `code` for /connect.
    if let Some(connection_id) = query.get("connection_id").or_else(|| query.get("code")) {
        params.push(format!("code={}", urlencoding_path(connection_id)));
    }
    if let Some(provider) = query.get("provider") {
        params.push(format!("provider={}", urlencoding_path(provider)));
    } else {
        params.push("provider=saltedge".to_owned());
    }
    if !params.is_empty() {
        target.push('?');
        target.push_str(&params.join("&"));
    }
    axum::response::Redirect::temporary(&target)
}

fn urlencoding_path(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for b in value.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char)
            }
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

/// Begin the OAuth link flow — returns a redirect URL.
pub async fn link(
    State(state): State<AppState>,
    current: CurrentUser,
    client: crate::auth::ClientInfo,
    JsonBody(payload): JsonBody<LinkRequest>,
) -> Result<Json<LinkResponse>, ApiError> {
    if let Err(retry_after) = state
        .rate_limiter
        .check(crate::rate_limit::Bucket::BankLink, client.ip)
    {
        return Err(ApiError::rate_limited(retry_after));
    }

    let provider = Provider::new(&payload.provider, &state.config, current.household.id)?;
    let oauth_state = oauth_state::issue(&state.db, binding(&current, &payload.provider)).await?;
    let redirect_url = provider
        .link_url(&redirect_uri(&state), &oauth_state)
        .await
        .map_err(|e| provider_failure("link", &e))?;
    Ok(Json(LinkResponse {
        redirect_url,
        state: oauth_state,
    }))
}

/// Exchange the OAuth code and store the connection with encrypted tokens.
pub async fn connect(
    State(state): State<AppState>,
    current: CurrentUser,
    client: crate::auth::ClientInfo,
    JsonBody(payload): JsonBody<ConnectRequest>,
) -> Result<impl IntoResponse, ApiError> {
    if let Err(retry_after) = state
        .rate_limiter
        .check(crate::rate_limit::Bucket::BankConnect, client.ip)
    {
        return Err(ApiError::rate_limited(retry_after));
    }

    let provider = Provider::new(&payload.provider, &state.config, current.household.id)?;

    // The state must have been issued to *this* session/user/household for
    // *this* provider, be unexpired, and is spent here (single use). Reasons are
    // deliberately not distinguished in the response.
    if !oauth_state::consume(
        &state.db,
        binding(&current, &payload.provider),
        &payload.state,
    )
    .await?
    {
        return Err(ApiError::bad_request(
            "invalid_oauth_state",
            "The bank link request is invalid or has expired. Start again.",
        ));
    }

    let token_bundle: TokenBundle = provider
        .exchange_code(&payload.code, &payload.state, &redirect_uri(&state))
        .await
        .map_err(|e| provider_failure("connect", &e))?;

    let token_json = serde_json::to_string(&token_bundle).map_err(|_| ApiError::internal())?;
    let token_enc = state.bank_keys.encrypt(
        token_json.as_bytes(),
        encryption::Aad::bank_token(current.user.id, current.household.id),
    )?;

    let row = repository::create_connection(
        &state.db,
        repository::CreateConnection {
            household_id: current.household.id,
            owner_user_id: current.user.id,
            provider: payload.provider.clone(),
            external_ref: token_bundle.external_ref.clone(),
            token_enc,
            consent_expires_at: token_bundle.consent_expires_at,
        },
    )
    .await?;

    audit::record_best_effort(
        &state.db,
        AuditEntry::new("bank_connection_created")
            .user(current.user.id)
            .household(current.household.id)
            .entity("bank_connection", row.id),
    )
    .await;

    Ok((
        StatusCode::CREATED,
        Json(repository::BankConnectionView::from(row)),
    ))
}

/// Trigger an immediate sync for a connection.
pub async fn sync_now(
    State(state): State<AppState>,
    current: CurrentUser,
    Path(connection_id): Path<Uuid>,
) -> Result<Json<repository::SyncJobView>, ApiError> {
    let conn = repository::get_connection(
        &state.db,
        connection_id,
        current.household.id,
        current.user.id,
    )
    .await?
    .ok_or_else(ApiError::not_found)?;

    if conn.status == "revoked" {
        return Err(ApiError::bad_request("revoked", "Connection is revoked."));
    }

    // Decrypt token bundle (AAD bound to owner + household).
    let token_json = state.bank_keys.decrypt(
        &conn.token_enc,
        encryption::Aad::bank_token(conn.owner_user_id, conn.household_id),
    )?;
    let token_bundle: TokenBundle = serde_json::from_slice(&token_json)
        .map_err(|_| ApiError::bad_request("invalid_token", "Could not parse token bundle."))?;

    let provider = Provider::new(&conn.provider, &state.config, current.household.id)?;

    // Create a sync job record.
    let job = repository::create_sync_job(
        &state.db,
        conn.id,
        current.household.id,
        Some(current.user.id),
    )
    .await?;

    // Run the sync.
    let result = provider.sync(&token_bundle, None).await;
    match result {
        Err(e) => {
            tracing::warn!(error = %e, connection_id = %conn.id, "bank provider sync failed");
            repository::finish_sync_job(
                &state.db,
                job.id,
                repository::FinishJob {
                    status: "error".into(),
                    fetched_count: 0,
                    imported_count: 0,
                    skipped_count: 0,
                    error_message: Some(SYNC_ERROR_MESSAGE.to_owned()),
                },
            )
            .await?;
            repository::update_after_sync(&state.db, conn.id, "error").await?;
            Err(ApiError::bad_request("sync_error", SYNC_ERROR_MESSAGE))
        }
        Ok((txns, _cursor)) => {
            let fetched = txns.len() as i32;
            let mut imported = 0i32;
            let mut skipped = 0i32;

            // Find the first household account owned by this user to attach the transactions.
            // In a real provider flow the account_id would come from the token_bundle mapping;
            // the stub uses the first accessible account found.
            let account_id: Option<Uuid> = sqlx::query_scalar::<_, Option<Uuid>>(
                "SELECT id FROM accounts WHERE household_id=$1 AND owner_user_id=$2 AND is_archived=FALSE LIMIT 1",
            )
            .bind(current.household.id)
            .bind(current.user.id)
            .fetch_optional(&state.db)
            .await?
            .flatten();

            if let Some(account_id) = account_id {
                for tx in txns {
                    // Dedupe check by external_id.
                    let exists: bool = sqlx::query_scalar::<_, bool>(
                        "SELECT EXISTS(SELECT 1 FROM transactions WHERE account_id=$1 AND external_id=$2)",
                    )
                    .bind(account_id)
                    .bind(&tx.external_id)
                    .fetch_one(&state.db)
                    .await?;

                    if exists {
                        skipped += 1;
                        continue;
                    }

                    sqlx::query(
                        r#"
                        INSERT INTO transactions
                            (household_id, account_id, booked_at, amount_minor, currency,
                             payee, notes, external_id, created_by)
                        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)
                        "#,
                    )
                    .bind(current.household.id)
                    .bind(account_id)
                    .bind(tx.booked_at)
                    .bind(tx.amount_minor)
                    .bind(&tx.currency)
                    .bind(tx.payee.as_deref())
                    .bind(tx.notes.as_deref())
                    .bind(&tx.external_id)
                    .bind(current.user.id)
                    .execute(&state.db)
                    .await?;

                    imported += 1;
                }
            } else {
                skipped = fetched;
            }

            repository::finish_sync_job(
                &state.db,
                job.id,
                repository::FinishJob {
                    status: "success".into(),
                    fetched_count: fetched,
                    imported_count: imported,
                    skipped_count: skipped,
                    error_message: None,
                },
            )
            .await?;
            repository::update_after_sync(&state.db, conn.id, "active").await?;

            audit::record_best_effort(
                &state.db,
                AuditEntry::new("bank_sync_completed")
                    .user(current.user.id)
                    .household(current.household.id)
                    .entity("bank_connection", conn.id),
            )
            .await;

            // Re-fetch finished job to return accurate counts.
            let jobs = repository::list_sync_jobs(&state.db, conn.id, current.household.id).await?;
            let view = jobs
                .into_iter()
                .find(|j| j.id == job.id)
                .map(repository::SyncJobView::from)
                .ok_or_else(ApiError::internal)?;

            Ok(Json(view))
        }
    }
}

/// Revoke a bank connection.
pub async fn revoke(
    State(state): State<AppState>,
    current: CurrentUser,
    Path(connection_id): Path<Uuid>,
) -> Result<StatusCode, ApiError> {
    let conn = repository::get_connection(
        &state.db,
        connection_id,
        current.household.id,
        current.user.id,
    )
    .await?
    .ok_or_else(ApiError::not_found)?;

    // Best-effort token revocation on the provider side.
    if let Ok(token_json) = state.bank_keys.decrypt(
        &conn.token_enc,
        encryption::Aad::bank_token(conn.owner_user_id, conn.household_id),
    ) && let Ok(token_bundle) = serde_json::from_slice::<TokenBundle>(&token_json)
        && let Ok(provider) = Provider::new(&conn.provider, &state.config, current.household.id)
    {
        let _ = provider.revoke(&token_bundle).await;
    }

    let found =
        repository::revoke_connection(&state.db, conn.id, current.household.id, current.user.id)
            .await?;

    if !found {
        return Err(ApiError::not_found());
    }

    audit::record_best_effort(
        &state.db,
        AuditEntry::new("bank_connection_revoked")
            .user(current.user.id)
            .household(current.household.id)
            .entity("bank_connection", conn.id),
    )
    .await;

    Ok(StatusCode::NO_CONTENT)
}
