use axum::{
    Json,
    extract::{Path, Query, State},
    http::StatusCode,
    response::IntoResponse,
};
use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::repository;
use crate::{
    AppState,
    audit::{self, AuditEntry},
    auth::CurrentUser,
    error::ApiError,
    validation::JsonBody,
};

// ---------------------------------------------------------------------------
// View
// ---------------------------------------------------------------------------

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BudgetView {
    pub id: Uuid,
    pub household_id: Uuid,
    pub owner_user_id: Option<Uuid>,
    pub category_id: Uuid,
    pub category_name: Option<String>,
    pub period_month: String,
    pub limit_minor: i64,
    pub spent_minor: i64,
    /// Remaining = limit − spent (may be negative if over budget).
    pub remaining_minor: i64,
    /// Percentage spent (0–100+).
    pub spent_pct: f64,
    pub created_at: String,
    pub updated_at: String,
}

impl From<repository::BudgetWithSpend> for BudgetView {
    fn from(r: repository::BudgetWithSpend) -> Self {
        let remaining = r.limit_minor - r.spent_minor;
        let pct = if r.limit_minor > 0 {
            (r.spent_minor as f64 / r.limit_minor as f64) * 100.0
        } else {
            0.0
        };
        Self {
            id: r.id,
            household_id: r.household_id,
            owner_user_id: r.owner_user_id,
            category_id: r.category_id,
            category_name: r.category_name,
            period_month: r.period_month.to_string(),
            limit_minor: r.limit_minor,
            spent_minor: r.spent_minor,
            remaining_minor: remaining,
            spent_pct: pct,
            created_at: r.created_at.to_rfc3339(),
            updated_at: r.updated_at.to_rfc3339(),
        }
    }
}

// ---------------------------------------------------------------------------
// Requests
// ---------------------------------------------------------------------------

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ListBudgetsQuery {
    /// ISO date for first day of the month, e.g. "2026-11-01".
    /// Defaults to current month.
    pub period_month: Option<NaiveDate>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpsertBudgetRequest {
    pub category_id: Uuid,
    pub period_month: NaiveDate,
    pub limit_minor: i64,
    /// true = personal budget; false/omitted = shared household budget
    #[serde(default)]
    pub personal: bool,
}

// ---------------------------------------------------------------------------
// Handlers
// ---------------------------------------------------------------------------

pub async fn list_budgets(
    State(state): State<AppState>,
    current: CurrentUser,
    Query(params): Query<ListBudgetsQuery>,
) -> Result<Json<Vec<BudgetView>>, ApiError> {
    let now = chrono::Utc::now().date_naive();
    let month = params
        .period_month
        .unwrap_or_else(|| NaiveDate::from_ymd_opt(now.year(), now.month(), 1).unwrap_or(now));
    // Normalise to first of month.
    let month_start = NaiveDate::from_ymd_opt(month.year(), month.month(), 1).unwrap_or(month);

    let rows = repository::list_budgets(
        &state.db,
        current.household.id,
        current.user.id,
        month_start,
    )
    .await?;

    Ok(Json(rows.into_iter().map(BudgetView::from).collect()))
}

pub async fn upsert_budget(
    State(state): State<AppState>,
    current: CurrentUser,
    JsonBody(payload): JsonBody<UpsertBudgetRequest>,
) -> Result<impl IntoResponse, ApiError> {
    if payload.limit_minor <= 0 {
        return Err(ApiError::bad_request(
            "invalid_limit",
            "Limit must be a positive amount.",
        ));
    }
    let month_start =
        NaiveDate::from_ymd_opt(payload.period_month.year(), payload.period_month.month(), 1)
            .unwrap_or(payload.period_month);

    // A budget may only limit a category that belongs to this household.
    crate::household_scope::ensure_category_in_household(
        &state.db,
        payload.category_id,
        current.household.id,
    )
    .await?;

    let owner = if payload.personal {
        Some(current.user.id)
    } else {
        if !current.role.can_manage_steering() {
            return Err(ApiError::forbidden());
        }
        None
    };

    let mut tx = state.db.begin().await?;
    let row = repository::upsert_budget(
        &mut tx,
        repository::CreateBudget {
            household_id: current.household.id,
            owner_user_id: owner,
            category_id: payload.category_id,
            period_month: month_start,
            limit_minor: payload.limit_minor,
        },
    )
    .await?;
    audit::record_in_tx(
        &mut tx,
        AuditEntry::new("budget_upserted")
            .user(current.user.id)
            .household(current.household.id)
            .entity("budget", row.id),
    )
    .await?;
    tx.commit().await?;

    Ok((StatusCode::OK, Json(serde_json::json!({ "id": row.id }))))
}

pub async fn delete_budget(
    State(state): State<AppState>,
    current: CurrentUser,
    Path(budget_id): Path<Uuid>,
) -> Result<StatusCode, ApiError> {
    let mut tx = state.db.begin().await?;
    let found = repository::delete_budget(
        &mut tx,
        budget_id,
        current.household.id,
        current.user.id,
        current.role.can_manage_steering(),
    )
    .await?;
    if !found {
        return Err(ApiError::not_found());
    }
    audit::record_in_tx(
        &mut tx,
        AuditEntry::new("budget_deleted")
            .user(current.user.id)
            .household(current.household.id)
            .entity("budget", budget_id),
    )
    .await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

// Need to pull in Datelike for month()/year() calls.
use chrono::Datelike;
