use axum::{
    Json,
    extract::{Path, State},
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
pub struct RecurringRuleView {
    pub id: Uuid,
    pub household_id: Uuid,
    pub owner_user_id: Option<Uuid>,
    pub account_id: Option<Uuid>,
    pub category_id: Option<Uuid>,
    pub name: String,
    pub payee: Option<String>,
    pub amount_minor: i64,
    pub currency: String,
    pub frequency: String,
    pub next_due: String,
    pub end_date: Option<String>,
    pub auto_post: bool,
    pub is_active: bool,
    pub created_at: String,
}

impl From<repository::RecurringRuleRow> for RecurringRuleView {
    fn from(r: repository::RecurringRuleRow) -> Self {
        Self {
            id: r.id,
            household_id: r.household_id,
            owner_user_id: r.owner_user_id,
            account_id: r.account_id,
            category_id: r.category_id,
            name: r.name,
            payee: r.payee,
            amount_minor: r.amount_minor,
            currency: r.currency,
            frequency: r.frequency,
            next_due: r.next_due.to_string(),
            end_date: r.end_date.map(|d| d.to_string()),
            auto_post: r.auto_post,
            is_active: r.is_active,
            created_at: r.created_at.to_rfc3339(),
        }
    }
}

// ---------------------------------------------------------------------------
// Requests
// ---------------------------------------------------------------------------

const VALID_FREQUENCIES: &[&str] = &[
    "daily",
    "weekly",
    "biweekly",
    "monthly",
    "quarterly",
    "yearly",
];

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateRuleRequest {
    pub name: String,
    pub amount_minor: i64,
    pub currency: String,
    pub frequency: String,
    pub next_due: NaiveDate,
    pub account_id: Option<Uuid>,
    pub category_id: Option<Uuid>,
    pub payee: Option<String>,
    pub end_date: Option<NaiveDate>,
    #[serde(default)]
    pub auto_post: bool,
    #[serde(default)]
    pub personal: bool,
}

// ---------------------------------------------------------------------------
// Handlers
// ---------------------------------------------------------------------------

pub async fn list_rules(
    State(state): State<AppState>,
    current: CurrentUser,
) -> Result<Json<Vec<RecurringRuleView>>, ApiError> {
    let rows = repository::list_rules(&state.db, current.household.id, current.user.id).await?;
    Ok(Json(
        rows.into_iter().map(RecurringRuleView::from).collect(),
    ))
}

pub async fn upcoming(
    State(state): State<AppState>,
    current: CurrentUser,
) -> Result<Json<Vec<RecurringRuleView>>, ApiError> {
    let rows =
        repository::upcoming_bills(&state.db, current.household.id, current.user.id, 30).await?;
    Ok(Json(
        rows.into_iter().map(RecurringRuleView::from).collect(),
    ))
}

pub async fn create_rule(
    State(state): State<AppState>,
    current: CurrentUser,
    JsonBody(payload): JsonBody<CreateRuleRequest>,
) -> Result<impl IntoResponse, ApiError> {
    let name = payload.name.trim().to_owned();
    if name.is_empty() || name.len() > 100 {
        return Err(ApiError::bad_request(
            "invalid_name",
            "Name must be 1–100 characters.",
        ));
    }
    if payload.amount_minor == 0 {
        return Err(ApiError::bad_request(
            "invalid_amount",
            "Amount must not be zero.",
        ));
    }
    let currency = crate::validation::normalize_currency(&payload.currency);
    if crate::validation::validate_currency(&currency).is_err() {
        return Err(ApiError::bad_request(
            "invalid_currency",
            "Currency must be a 3-letter ISO code (use ILS for NIS).",
        ));
    }
    if !VALID_FREQUENCIES.contains(&payload.frequency.as_str()) {
        return Err(ApiError::bad_request(
            "invalid_frequency",
            "Invalid frequency.",
        ));
    }

    // Account and category links must stay inside the household; shared rules
    // may only reference household-visible accounts.
    if let Some(account_id) = payload.account_id {
        let scope = crate::household_scope::load_account_for_viewer(
            &state.db,
            account_id,
            current.household.id,
            current.user.id,
        )
        .await?;
        crate::household_scope::ensure_account_link(&scope, !payload.personal)?;
    }
    if let Some(category_id) = payload.category_id {
        crate::household_scope::ensure_category_in_household(
            &state.db,
            category_id,
            current.household.id,
        )
        .await?;
    }

    let owner = if payload.personal {
        Some(current.user.id)
    } else {
        if !current.role.can_manage_steering() {
            return Err(ApiError::forbidden());
        }
        None
    };

    let mut tx = state.db.begin().await?;
    let row = repository::create_rule(
        &mut tx,
        repository::CreateRule {
            household_id: current.household.id,
            owner_user_id: owner,
            account_id: payload.account_id,
            category_id: payload.category_id,
            name,
            payee: payload
                .payee
                .map(|s| s.trim().to_owned())
                .filter(|s| !s.is_empty()),
            amount_minor: payload.amount_minor,
            currency,
            frequency: payload.frequency,
            next_due: payload.next_due,
            end_date: payload.end_date,
            auto_post: payload.auto_post,
        },
    )
    .await?;
    audit::record_in_tx(
        &mut tx,
        AuditEntry::new("recurring_rule_created")
            .user(current.user.id)
            .household(current.household.id)
            .entity("recurring_rule", row.id),
    )
    .await?;
    tx.commit().await?;

    Ok((StatusCode::CREATED, Json(RecurringRuleView::from(row))))
}

pub async fn delete_rule(
    State(state): State<AppState>,
    current: CurrentUser,
    Path(rule_id): Path<Uuid>,
) -> Result<StatusCode, ApiError> {
    let mut tx = state.db.begin().await?;
    let found = repository::delete_rule(
        &mut tx,
        rule_id,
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
        AuditEntry::new("recurring_rule_deleted")
            .user(current.user.id)
            .household(current.household.id)
            .entity("recurring_rule", rule_id),
    )
    .await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}
