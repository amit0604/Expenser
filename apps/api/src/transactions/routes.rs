use axum::{
    Json,
    extract::{Path, Query, State},
    http::StatusCode,
    response::IntoResponse,
};
use chrono::{DateTime, NaiveDate, Utc};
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
// View
// ---------------------------------------------------------------------------

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TransactionView {
    pub id: Uuid,
    pub household_id: Uuid,
    pub account_id: Uuid,
    pub booked_at: NaiveDate,
    pub amount_minor: i64,
    pub currency: String,
    pub category_id: Option<Uuid>,
    pub payee: Option<String>,
    pub notes: Option<String>,
    pub transfer_group_id: Option<Uuid>,
    pub created_by: Option<Uuid>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl From<repository::TransactionRow> for TransactionView {
    fn from(r: repository::TransactionRow) -> Self {
        Self {
            id: r.id,
            household_id: r.household_id,
            account_id: r.account_id,
            booked_at: r.booked_at,
            amount_minor: r.amount_minor,
            currency: r.currency,
            category_id: r.category_id,
            payee: r.payee,
            notes: r.notes,
            transfer_group_id: r.transfer_group_id,
            created_by: r.created_by,
            created_at: r.created_at,
            updated_at: r.updated_at,
        }
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TransactionListResponse {
    pub items: Vec<TransactionView>,
    pub total: i64,
    pub limit: i64,
    pub offset: i64,
}

// ---------------------------------------------------------------------------
// Request bodies
// ---------------------------------------------------------------------------

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ListTransactionsQuery {
    pub account_id: Option<Uuid>,
    #[serde(default = "default_limit")]
    pub limit: i64,
    #[serde(default)]
    pub offset: i64,
}

fn default_limit() -> i64 {
    50
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateTransactionRequest {
    pub account_id: Uuid,
    pub booked_at: NaiveDate,
    /// Positive = income / credit, negative = expense / debit (minor units).
    pub amount_minor: i64,
    pub currency: String,
    pub category_id: Option<Uuid>,
    pub payee: Option<String>,
    pub notes: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateTransferRequest {
    /// Account to debit (amount leaves this account).
    pub from_account_id: Uuid,
    /// Account to credit (amount enters this account).
    pub to_account_id: Uuid,
    pub booked_at: NaiveDate,
    /// Positive value — the amount being transferred in minor units.
    pub amount_minor: i64,
    pub currency: String,
    pub notes: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateTransactionRequest {
    pub booked_at: Option<NaiveDate>,
    pub amount_minor: Option<i64>,
    /// `null` in JSON clears the category; absence leaves it unchanged.
    pub category_id: Option<Option<Uuid>>,
    pub payee: Option<Option<String>>,
    pub notes: Option<Option<String>>,
}

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

fn validate_currency_code(currency: &str) -> bool {
    crate::validation::validate_currency(currency).is_ok()
}

// ---------------------------------------------------------------------------
// Handlers
// ---------------------------------------------------------------------------

pub async fn list_transactions(
    State(state): State<AppState>,
    current: CurrentUser,
    Query(params): Query<ListTransactionsQuery>,
) -> Result<Json<TransactionListResponse>, ApiError> {
    let limit = params.limit.clamp(1, 200);
    let offset = params.offset.max(0);

    let (items, total) = tokio::try_join!(
        repository::list_transactions(
            &state.db,
            repository::ListTransactionsFilter {
                household_id: current.household.id,
                viewer_user_id: current.user.id,
                account_id: params.account_id,
                limit,
                offset,
            },
        ),
        repository::count_transactions(
            &state.db,
            current.household.id,
            current.user.id,
            params.account_id,
        ),
    )?;

    Ok(Json(TransactionListResponse {
        items: items.into_iter().map(TransactionView::from).collect(),
        total,
        limit,
        offset,
    }))
}

pub async fn get_transaction(
    State(state): State<AppState>,
    current: CurrentUser,
    Path(transaction_id): Path<Uuid>,
) -> Result<Json<TransactionView>, ApiError> {
    let row = repository::get_transaction(
        &state.db,
        transaction_id,
        current.household.id,
        current.user.id,
    )
    .await?
    .ok_or_else(ApiError::not_found)?;

    Ok(Json(TransactionView::from(row)))
}

pub async fn create_transaction(
    State(state): State<AppState>,
    current: CurrentUser,
    JsonBody(payload): JsonBody<CreateTransactionRequest>,
) -> Result<impl IntoResponse, ApiError> {
    let currency = crate::validation::normalize_currency(&payload.currency);
    if !validate_currency_code(&currency) {
        return Err(ApiError::bad_request(
            "invalid_currency",
            "Currency must be a 3-letter ISO code (use ILS for NIS).",
        ));
    }
    if let Some(ref p) = payload.payee
        && p.len() > 200
    {
        return Err(ApiError::bad_request(
            "invalid_payee",
            "Payee must be ≤200 characters.",
        ));
    }
    if let Some(ref n) = payload.notes
        && n.len() > 1000
    {
        return Err(ApiError::bad_request(
            "invalid_notes",
            "Notes must be ≤1000 characters.",
        ));
    }

    // Verify the account exists and is accessible to the viewer.
    let account = crate::accounts::repository::get_account(
        &state.db,
        payload.account_id,
        current.household.id,
        current.user.id,
    )
    .await?;
    if account.is_none() {
        return Err(ApiError::not_found());
    }

    // Never accept a category UUID from another household (IDOR).
    if let Some(category_id) = payload.category_id {
        crate::household_scope::ensure_category_in_household(
            &state.db,
            category_id,
            current.household.id,
        )
        .await?;
    }

    let mut transaction = state.db.begin().await?;
    let row = repository::create_transaction(
        &mut transaction,
        repository::CreateTransaction {
            household_id: current.household.id,
            account_id: payload.account_id,
            booked_at: payload.booked_at,
            amount_minor: payload.amount_minor,
            currency,
            category_id: payload.category_id,
            payee: payload
                .payee
                .map(|s| s.trim().to_owned())
                .filter(|s| !s.is_empty()),
            notes: payload
                .notes
                .map(|s| s.trim().to_owned())
                .filter(|s| !s.is_empty()),
            transfer_group_id: None,
            created_by: Some(current.user.id),
        },
    )
    .await?;

    audit::record_in_tx(
        &mut transaction,
        AuditEntry::new("transaction_created")
            .user(current.user.id)
            .household(current.household.id)
            .entity("transaction", row.id),
    )
    .await?;
    transaction.commit().await?;

    Ok((StatusCode::CREATED, Json(TransactionView::from(row))))
}

pub async fn create_transfer(
    State(state): State<AppState>,
    current: CurrentUser,
    JsonBody(payload): JsonBody<CreateTransferRequest>,
) -> Result<impl IntoResponse, ApiError> {
    let currency = crate::validation::normalize_currency(&payload.currency);
    if !validate_currency_code(&currency) {
        return Err(ApiError::bad_request(
            "invalid_currency",
            "Currency must be a 3-letter ISO code.",
        ));
    }
    if payload.amount_minor <= 0 {
        return Err(ApiError::bad_request(
            "invalid_amount",
            "Transfer amount must be positive.",
        ));
    }
    if payload.from_account_id == payload.to_account_id {
        return Err(ApiError::bad_request(
            "same_account",
            "From and to accounts must differ.",
        ));
    }

    // Verify both accounts are accessible.
    let from = crate::accounts::repository::get_account(
        &state.db,
        payload.from_account_id,
        current.household.id,
        current.user.id,
    )
    .await?;
    let to = crate::accounts::repository::get_account(
        &state.db,
        payload.to_account_id,
        current.household.id,
        current.user.id,
    )
    .await?;
    if from.is_none() || to.is_none() {
        return Err(ApiError::not_found());
    }

    let transfer_group_id = Uuid::new_v4();
    let mut tx = state.db.begin().await?;

    let debit = repository::create_transaction(
        &mut tx,
        repository::CreateTransaction {
            household_id: current.household.id,
            account_id: payload.from_account_id,
            booked_at: payload.booked_at,
            amount_minor: -payload.amount_minor,
            currency: currency.clone(),
            category_id: None,
            payee: None,
            notes: payload
                .notes
                .clone()
                .map(|s| s.trim().to_owned())
                .filter(|s| !s.is_empty()),
            transfer_group_id: Some(transfer_group_id),
            created_by: Some(current.user.id),
        },
    )
    .await?;

    let credit = repository::create_transaction(
        &mut tx,
        repository::CreateTransaction {
            household_id: current.household.id,
            account_id: payload.to_account_id,
            booked_at: payload.booked_at,
            amount_minor: payload.amount_minor,
            currency,
            category_id: None,
            payee: None,
            notes: payload
                .notes
                .map(|s| s.trim().to_owned())
                .filter(|s| !s.is_empty()),
            transfer_group_id: Some(transfer_group_id),
            created_by: Some(current.user.id),
        },
    )
    .await?;

    audit::record_in_tx(
        &mut tx,
        AuditEntry::new("transfer_created")
            .user(current.user.id)
            .household(current.household.id)
            .entity("transaction", debit.id),
    )
    .await?;
    tx.commit().await?;

    Ok((
        StatusCode::CREATED,
        Json(serde_json::json!({
            "debit": TransactionView::from(debit),
            "credit": TransactionView::from(credit),
            "transferGroupId": transfer_group_id,
        })),
    ))
}

pub async fn update_transaction(
    State(state): State<AppState>,
    current: CurrentUser,
    Path(transaction_id): Path<Uuid>,
    JsonBody(payload): JsonBody<UpdateTransactionRequest>,
) -> Result<Json<TransactionView>, ApiError> {
    if payload.booked_at.is_none()
        && payload.amount_minor.is_none()
        && payload.category_id.is_none()
        && payload.payee.is_none()
        && payload.notes.is_none()
    {
        return Err(ApiError::bad_request(
            "no_changes",
            "Provide at least one field.",
        ));
    }

    // Setting or changing a category must stay inside the caller's household.
    if let Some(Some(category_id)) = payload.category_id {
        crate::household_scope::ensure_category_in_household(
            &state.db,
            category_id,
            current.household.id,
        )
        .await?;
    }

    let mut tx = state.db.begin().await?;
    let updated = repository::update_transaction(
        &mut tx,
        transaction_id,
        current.household.id,
        current.user.id,
        repository::UpdateTransaction {
            booked_at: payload.booked_at,
            amount_minor: payload.amount_minor,
            category_id: payload.category_id,
            payee: payload.payee,
            notes: payload.notes,
        },
    )
    .await?
    .ok_or_else(ApiError::not_found)?;

    audit::record_in_tx(
        &mut tx,
        AuditEntry::new("transaction_updated")
            .user(current.user.id)
            .household(current.household.id)
            .entity("transaction", updated.id),
    )
    .await?;
    tx.commit().await?;

    Ok(Json(TransactionView::from(updated)))
}

pub async fn delete_transaction(
    State(state): State<AppState>,
    current: CurrentUser,
    Path(transaction_id): Path<Uuid>,
) -> Result<StatusCode, ApiError> {
    let mut tx = state.db.begin().await?;
    let found = repository::delete_transaction(
        &mut tx,
        transaction_id,
        current.household.id,
        current.user.id,
    )
    .await?;

    if !found {
        return Err(ApiError::not_found());
    }

    audit::record_in_tx(
        &mut tx,
        AuditEntry::new("transaction_deleted")
            .user(current.user.id)
            .household(current.household.id)
            .entity("transaction", transaction_id),
    )
    .await?;
    tx.commit().await?;

    Ok(StatusCode::NO_CONTENT)
}
