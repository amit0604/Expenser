use axum::{
    Json,
    extract::{Path, State},
    http::StatusCode,
    response::IntoResponse,
};
use chrono::{Datelike, NaiveDate};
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
pub struct GoalView {
    pub id: Uuid,
    pub household_id: Uuid,
    pub owner_user_id: Option<Uuid>,
    pub name: String,
    pub target_minor: i64,
    pub target_date: Option<String>,
    pub account_id: Option<Uuid>,
    pub status: String,
    pub current_minor: i64,
    pub progress_pct: f64,
    /// Months remaining until target_date, or null if no deadline.
    pub months_remaining: Option<i64>,
    /// Suggested monthly contribution to hit the goal by the deadline.
    pub suggested_monthly_minor: Option<i64>,
    pub created_at: String,
    pub updated_at: String,
}

impl From<repository::GoalWithProgress> for GoalView {
    fn from(r: repository::GoalWithProgress) -> Self {
        let progress_pct = if r.target_minor > 0 {
            (r.current_minor.max(0) as f64 / r.target_minor as f64 * 100.0).min(100.0)
        } else {
            0.0
        };

        let today = chrono::Utc::now().date_naive();
        let months_remaining = r.target_date.map(|d| {
            let diff_months =
                (d.year() - today.year()) * 12 + d.month() as i32 - today.month() as i32;
            diff_months.max(0) as i64
        });

        let suggested_monthly_minor = months_remaining.and_then(|m| {
            if m <= 0 {
                return None;
            }
            let remaining = r.target_minor - r.current_minor.max(0);
            if remaining <= 0 {
                None
            } else {
                Some(remaining / m)
            }
        });

        Self {
            id: r.id,
            household_id: r.household_id,
            owner_user_id: r.owner_user_id,
            name: r.name,
            target_minor: r.target_minor,
            target_date: r.target_date.map(|d| d.to_string()),
            account_id: r.account_id,
            status: r.status,
            current_minor: r.current_minor.max(0),
            progress_pct,
            months_remaining,
            suggested_monthly_minor,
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
pub struct CreateGoalRequest {
    pub name: String,
    pub target_minor: i64,
    pub target_date: Option<NaiveDate>,
    pub account_id: Option<Uuid>,
    #[serde(default)]
    pub personal: bool,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateGoalRequest {
    pub name: Option<String>,
    pub target_minor: Option<i64>,
    pub target_date: Option<Option<NaiveDate>>,
    pub account_id: Option<Option<Uuid>>,
    pub status: Option<String>,
}

// ---------------------------------------------------------------------------
// Handlers
// ---------------------------------------------------------------------------

pub async fn list_goals(
    State(state): State<AppState>,
    current: CurrentUser,
) -> Result<Json<Vec<GoalView>>, ApiError> {
    let rows = repository::list_goals(&state.db, current.household.id, current.user.id).await?;
    Ok(Json(rows.into_iter().map(GoalView::from).collect()))
}

pub async fn create_goal(
    State(state): State<AppState>,
    current: CurrentUser,
    JsonBody(payload): JsonBody<CreateGoalRequest>,
) -> Result<impl IntoResponse, ApiError> {
    let name = payload.name.trim().to_owned();
    if name.is_empty() || name.len() > 100 {
        return Err(ApiError::bad_request(
            "invalid_name",
            "Name must be 1–100 characters.",
        ));
    }
    if payload.target_minor <= 0 {
        return Err(ApiError::bad_request(
            "invalid_target",
            "Target must be a positive amount.",
        ));
    }

    // Account links must be visible to the creator and, for shared goals,
    // household-visible so a private balance cannot leak through progress.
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

    let owner = if payload.personal {
        Some(current.user.id)
    } else {
        if !current.role.can_manage_steering() {
            return Err(ApiError::forbidden());
        }
        None
    };

    let mut tx = state.db.begin().await?;
    let row = repository::create_goal(
        &mut tx,
        repository::CreateGoal {
            household_id: current.household.id,
            owner_user_id: owner,
            name,
            target_minor: payload.target_minor,
            target_date: payload.target_date,
            account_id: payload.account_id,
        },
    )
    .await?;
    audit::record_in_tx(
        &mut tx,
        AuditEntry::new("goal_created")
            .user(current.user.id)
            .household(current.household.id)
            .entity("goal", row.id),
    )
    .await?;
    tx.commit().await?;

    // Re-fetch to get progress fields.
    let goals = repository::list_goals(&state.db, current.household.id, current.user.id).await?;
    let view = goals
        .into_iter()
        .find(|g| g.id == row.id)
        .map(GoalView::from)
        .ok_or_else(ApiError::internal)?;

    Ok((StatusCode::CREATED, Json(view)))
}

pub async fn update_goal(
    State(state): State<AppState>,
    current: CurrentUser,
    Path(goal_id): Path<Uuid>,
    JsonBody(payload): JsonBody<UpdateGoalRequest>,
) -> Result<Json<GoalView>, ApiError> {
    if let Some(ref name) = payload.name {
        let name = name.trim();
        if name.is_empty() || name.len() > 100 {
            return Err(ApiError::bad_request(
                "invalid_name",
                "Name must be 1–100 characters.",
            ));
        }
    }
    if let Some(t) = payload.target_minor
        && t <= 0
    {
        return Err(ApiError::bad_request(
            "invalid_target",
            "Target must be a positive amount.",
        ));
    }
    let valid_statuses = ["active", "paused", "achieved", "cancelled"];
    if let Some(ref s) = payload.status
        && !valid_statuses.contains(&s.as_str())
    {
        return Err(ApiError::bad_request(
            "invalid_status",
            "Invalid goal status.",
        ));
    }

    // Changing the linked account follows the same visibility policy as
    // creation. Fetch the goal first so the shared/personal decision comes from
    // the stored row, not the request.
    if let Some(Some(account_id)) = payload.account_id {
        let goal = repository::get_goal(&state.db, goal_id, current.household.id, current.user.id)
            .await?
            .ok_or_else(ApiError::not_found)?;
        let scope = crate::household_scope::load_account_for_viewer(
            &state.db,
            account_id,
            current.household.id,
            current.user.id,
        )
        .await?;
        crate::household_scope::ensure_account_link(&scope, goal.owner_user_id.is_none())?;
    }

    let mut tx = state.db.begin().await?;
    let updated = repository::update_goal(
        &mut tx,
        goal_id,
        current.household.id,
        current.user.id,
        current.role.can_manage_steering(),
        repository::UpdateGoal {
            name: payload.name.map(|s| s.trim().to_owned()),
            target_minor: payload.target_minor,
            target_date: payload.target_date,
            account_id: payload.account_id,
            status: payload.status,
        },
    )
    .await?
    .ok_or_else(ApiError::not_found)?;

    audit::record_in_tx(
        &mut tx,
        AuditEntry::new("goal_updated")
            .user(current.user.id)
            .household(current.household.id)
            .entity("goal", updated.id),
    )
    .await?;
    tx.commit().await?;

    let goals = repository::list_goals(&state.db, current.household.id, current.user.id).await?;
    let view = goals
        .into_iter()
        .find(|g| g.id == updated.id)
        .map(GoalView::from)
        .ok_or_else(ApiError::internal)?;

    Ok(Json(view))
}

pub async fn delete_goal(
    State(state): State<AppState>,
    current: CurrentUser,
    Path(goal_id): Path<Uuid>,
) -> Result<StatusCode, ApiError> {
    let mut tx = state.db.begin().await?;
    let found = repository::delete_goal(
        &mut tx,
        goal_id,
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
        AuditEntry::new("goal_deleted")
            .user(current.user.id)
            .household(current.household.id)
            .entity("goal", goal_id),
    )
    .await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}
