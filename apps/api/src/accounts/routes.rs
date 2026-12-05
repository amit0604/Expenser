use axum::{
    Json,
    extract::{Path, Query, State},
    http::StatusCode,
    response::IntoResponse,
};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::{
    AppState,
    audit::{self, AuditEntry},
    auth::CurrentUser,
    error::ApiError,
    validation::JsonBody,
};

use super::repository;

// ---------------------------------------------------------------------------
// View types (serialised to the client)
// ---------------------------------------------------------------------------

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AccountView {
    pub id: Uuid,
    pub household_id: Uuid,
    pub owner_user_id: Uuid,
    pub visibility: String,
    pub name: String,
    #[serde(rename = "type")]
    pub account_type: String,
    pub currency: String,
    pub opening_balance_minor: i64,
    pub balance_minor: i64,
    pub institution: Option<String>,
    pub last4: Option<String>,
    pub is_archived: bool,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl From<repository::AccountWithBalance> for AccountView {
    fn from(r: repository::AccountWithBalance) -> Self {
        Self {
            id: r.id,
            household_id: r.household_id,
            owner_user_id: r.owner_user_id,
            visibility: r.visibility,
            name: r.name,
            account_type: r.r#type,
            currency: r.currency,
            opening_balance_minor: r.opening_balance_minor,
            balance_minor: r.balance_minor,
            institution: r.institution,
            last4: r.last4,
            is_archived: r.is_archived,
            created_at: r.created_at,
            updated_at: r.updated_at,
        }
    }
}

// ---------------------------------------------------------------------------
// Request bodies
// ---------------------------------------------------------------------------

const VALID_TYPES: &[&str] = &[
    "checking",
    "savings",
    "credit_card",
    "cash",
    "loan",
    "investment",
    "other",
];

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateAccountRequest {
    pub name: String,
    #[serde(rename = "type")]
    pub account_type: String,
    pub currency: String,
    #[serde(default)]
    pub opening_balance_minor: i64,
    #[serde(default = "default_visibility")]
    pub visibility: String,
    pub institution: Option<String>,
    pub last4: Option<String>,
}

fn default_visibility() -> String {
    "private".to_owned()
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateAccountRequest {
    pub name: Option<String>,
    pub visibility: Option<String>,
    pub institution: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ListAccountsQuery {
    #[serde(default)]
    pub include_archived: bool,
}

// ---------------------------------------------------------------------------
// Handlers
// ---------------------------------------------------------------------------

pub async fn list_accounts(
    State(state): State<AppState>,
    current: CurrentUser,
    Query(params): Query<ListAccountsQuery>,
) -> Result<Json<Vec<AccountView>>, ApiError> {
    let rows = repository::list_accounts(
        &state.db,
        current.household.id,
        current.user.id,
        params.include_archived,
    )
    .await?;

    Ok(Json(rows.into_iter().map(AccountView::from).collect()))
}

pub async fn get_account(
    State(state): State<AppState>,
    current: CurrentUser,
    Path(account_id): Path<Uuid>,
) -> Result<Json<AccountView>, ApiError> {
    let row = repository::get_account(&state.db, account_id, current.household.id, current.user.id)
        .await?
        .ok_or_else(ApiError::not_found)?;

    Ok(Json(AccountView::from(row)))
}

pub async fn create_account(
    State(state): State<AppState>,
    current: CurrentUser,
    JsonBody(payload): JsonBody<CreateAccountRequest>,
) -> Result<impl IntoResponse, ApiError> {
    let name = payload.name.trim().to_owned();
    let currency = crate::validation::normalize_currency(&payload.currency);
    let visibility = payload.visibility.trim().to_lowercase();

    // Validate
    if name.is_empty() || name.len() > 100 {
        return Err(ApiError::bad_request(
            "invalid_name",
            "Name must be 1–100 characters.",
        ));
    }
    if !VALID_TYPES.contains(&payload.account_type.as_str()) {
        return Err(ApiError::bad_request(
            "invalid_type",
            "Invalid account type.",
        ));
    }
    if crate::validation::validate_currency(&currency).is_err() {
        return Err(ApiError::bad_request(
            "invalid_currency",
            "Currency must be a 3-letter ISO code (use ILS for NIS).",
        ));
    }
    if !matches!(visibility.as_str(), "private" | "household") {
        return Err(ApiError::bad_request(
            "invalid_visibility",
            "Visibility must be 'private' or 'household'.",
        ));
    }
    if let Some(ref l4) = payload.last4
        && (l4.len() != 4 || !l4.chars().all(|c| c.is_ascii_digit()))
    {
        return Err(ApiError::bad_request(
            "invalid_last4",
            "last4 must be exactly 4 digits.",
        ));
    }

    let mut transaction = state.db.begin().await?;
    let row = repository::create_account(
        &mut transaction,
        repository::CreateAccount {
            household_id: current.household.id,
            owner_user_id: current.user.id,
            visibility,
            name: name.clone(),
            account_type: payload.account_type.clone(),
            currency,
            opening_balance_minor: payload.opening_balance_minor,
            institution: payload
                .institution
                .map(|s| s.trim().to_owned())
                .filter(|s| !s.is_empty()),
            last4: payload.last4,
        },
    )
    .await?;

    audit::record_in_tx(
        &mut transaction,
        AuditEntry::new("account_created")
            .user(current.user.id)
            .household(current.household.id)
            .entity("account", row.id),
    )
    .await?;
    transaction.commit().await?;

    // Return with balance (which equals opening balance for a new account).
    let view = AccountView {
        id: row.id,
        household_id: row.household_id,
        owner_user_id: row.owner_user_id,
        visibility: row.visibility,
        name: row.name,
        account_type: row.r#type,
        currency: row.currency,
        opening_balance_minor: row.opening_balance_minor,
        balance_minor: row.opening_balance_minor,
        institution: row.institution,
        last4: row.last4,
        is_archived: row.is_archived,
        created_at: row.created_at,
        updated_at: row.updated_at,
    };

    Ok((StatusCode::CREATED, Json(view)))
}

pub async fn update_account(
    State(state): State<AppState>,
    current: CurrentUser,
    Path(account_id): Path<Uuid>,
    JsonBody(payload): JsonBody<UpdateAccountRequest>,
) -> Result<Json<AccountView>, ApiError> {
    if payload.name.is_none() && payload.visibility.is_none() && payload.institution.is_none() {
        return Err(ApiError::bad_request(
            "no_changes",
            "Provide at least one field.",
        ));
    }

    // Validate provided fields.
    if let Some(ref name) = payload.name {
        let name = name.trim();
        if name.is_empty() || name.len() > 100 {
            return Err(ApiError::bad_request(
                "invalid_name",
                "Name must be 1–100 characters.",
            ));
        }
    }
    if let Some(ref vis) = payload.visibility
        && !matches!(vis.as_str(), "private" | "household")
    {
        return Err(ApiError::bad_request(
            "invalid_visibility",
            "Visibility must be 'private' or 'household'.",
        ));
    }

    let mut transaction = state.db.begin().await?;
    let updated = repository::update_account(
        &mut transaction,
        account_id,
        current.household.id,
        current.user.id,
        repository::UpdateAccount {
            name: payload.name.map(|s| s.trim().to_owned()),
            visibility: payload.visibility,
            institution: payload
                .institution
                .map(|s| s.trim().to_owned())
                .filter(|s| !s.is_empty()),
        },
    )
    .await?
    .ok_or_else(ApiError::not_found)?;

    audit::record_in_tx(
        &mut transaction,
        AuditEntry::new("account_updated")
            .user(current.user.id)
            .household(current.household.id)
            .entity("account", updated.id),
    )
    .await?;
    transaction.commit().await?;

    // Re-fetch to get the updated balance.
    let with_balance =
        repository::get_account(&state.db, updated.id, current.household.id, current.user.id)
            .await?
            .ok_or_else(ApiError::internal)?;

    Ok(Json(AccountView::from(with_balance)))
}

pub async fn archive_account(
    State(state): State<AppState>,
    current: CurrentUser,
    Path(account_id): Path<Uuid>,
) -> Result<StatusCode, ApiError> {
    let mut transaction = state.db.begin().await?;
    let found = repository::archive_account(
        &mut transaction,
        account_id,
        current.household.id,
        current.user.id,
    )
    .await?;

    if !found {
        return Err(ApiError::not_found());
    }

    audit::record_in_tx(
        &mut transaction,
        AuditEntry::new("account_archived")
            .user(current.user.id)
            .household(current.household.id)
            .entity("account", account_id),
    )
    .await?;
    transaction.commit().await?;

    Ok(StatusCode::NO_CONTENT)
}
