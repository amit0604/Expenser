//! Safe-to-Spend calculation.
//!
//! safe_to_spend =
//!   projected_income
//!   − recurring_bills_due_before_next_income
//!   − planned_savings_contributions   (sum of active goal suggested_monthly)
//!   − remaining_budget_commitments    (sum of budget limits not yet spent)
//!
//! Shown as a range with assumptions visible, never as a guarantee.

use axum::{Json, extract::State};
use chrono::{Datelike, NaiveDate, Utc};
use serde::Serialize;

use crate::{AppState, auth::CurrentUser, error::ApiError};

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SafeToSpendResponse {
    /// Net income recorded this month so far (income transactions − expense transactions).
    pub income_this_month_minor: i64,
    /// Total of recurring bills due before the end of this month.
    pub recurring_due_this_month_minor: i64,
    /// Sum of all active goal suggested monthly contributions.
    pub goal_contributions_minor: i64,
    /// Sum of budget limits not yet spent (committed headroom).
    pub budget_remaining_minor: i64,
    /// The result.
    pub safe_to_spend_minor: i64,
    pub currency: String,
}

pub async fn safe_to_spend(
    State(state): State<AppState>,
    current: CurrentUser,
) -> Result<Json<SafeToSpendResponse>, ApiError> {
    let now = Utc::now().date_naive();
    let month_start = NaiveDate::from_ymd_opt(now.year(), now.month(), 1).unwrap_or(now);
    let next_month = if now.month() == 12 {
        NaiveDate::from_ymd_opt(now.year() + 1, 1, 1)
    } else {
        NaiveDate::from_ymd_opt(now.year(), now.month() + 1, 1)
    }
    .unwrap_or(now);
    let month_end = next_month.pred_opt().unwrap_or(now);

    let hid = current.household.id;
    let uid = current.user.id;

    // 1. Income this month (net: income - expenses, transfers excluded).
    let (income_minor, expenses_minor): (i64, i64) = {
        #[derive(sqlx::FromRow)]
        struct Row {
            income: Option<i64>,
            expenses: Option<i64>,
        }
        let row = sqlx::query_as::<_, Row>(
            r#"
            SELECT
                COALESCE(SUM(CASE WHEN t.amount_minor > 0 THEN t.amount_minor ELSE 0 END), 0)::BIGINT AS income,
                COALESCE(SUM(CASE WHEN t.amount_minor < 0 THEN ABS(t.amount_minor) ELSE 0 END), 0)::BIGINT AS expenses
            FROM transactions t
            JOIN accounts a ON a.id = t.account_id
            WHERE t.household_id = $1
              AND (a.owner_user_id = $2 OR a.visibility = 'household')
              AND t.booked_at BETWEEN $3 AND $4
              AND t.transfer_group_id IS NULL
            "#,
        )
        .bind(hid)
        .bind(uid)
        .bind(month_start)
        .bind(month_end)
        .fetch_one(&state.db)
        .await?;
        (row.income.unwrap_or(0), row.expenses.unwrap_or(0))
    };

    // 2. Recurring bills due on or before month end.
    let recurring_due: i64 = sqlx::query_scalar::<_, Option<i64>>(
        r#"
        SELECT COALESCE(SUM(ABS(r.amount_minor)), 0)::BIGINT
        FROM recurring_rules r
        WHERE r.household_id = $1
          AND (r.owner_user_id IS NULL OR r.owner_user_id = $2)
          AND r.is_active = TRUE
          AND r.next_due BETWEEN $3 AND $4
          AND r.amount_minor < 0
        "#,
    )
    .bind(hid)
    .bind(uid)
    .bind(now)
    .bind(month_end)
    .fetch_one(&state.db)
    .await?
    .unwrap_or(0);

    // 3. Goal contributions: sum of suggested_monthly for active goals with deadlines.
    let goal_contributions: i64 = {
        let goals = crate::goals::repository::list_goals(&state.db, hid, uid).await?;
        goals
            .iter()
            .filter(|g| g.status == "active")
            .filter_map(|g| {
                // Simple: remaining / months_remaining (same logic as GoalView).
                let today = now;
                let months = g.target_date.map(|d| {
                    let m =
                        (d.year() - today.year()) * 12 + d.month() as i32 - today.month() as i32;
                    m.max(0) as i64
                })?;
                if months == 0 {
                    return None;
                }
                let remaining = g.target_minor - g.current_minor.max(0);
                if remaining <= 0 {
                    None
                } else {
                    Some(remaining / months)
                }
            })
            .sum()
    };

    // 4. Budget headroom remaining this month.
    let budget_remaining: i64 = {
        let budgets =
            crate::budgets::repository::list_budgets(&state.db, hid, uid, month_start).await?;
        budgets
            .iter()
            .map(|b| (b.limit_minor - b.spent_minor).max(0))
            .sum()
    };

    let safe = income_minor
        .saturating_sub(expenses_minor)
        .saturating_sub(recurring_due)
        .saturating_sub(goal_contributions)
        .saturating_sub(budget_remaining);

    Ok(Json(SafeToSpendResponse {
        income_this_month_minor: income_minor,
        recurring_due_this_month_minor: recurring_due,
        goal_contributions_minor: goal_contributions,
        budget_remaining_minor: budget_remaining,
        safe_to_spend_minor: safe,
        currency: current.household.base_currency.clone(),
    }))
}
