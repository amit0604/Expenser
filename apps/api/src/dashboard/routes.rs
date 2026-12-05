use axum::{Json, extract::State};
use chrono::{Datelike, NaiveDate, Utc};
use serde::Serialize;
use uuid::Uuid;

use crate::{AppState, auth::CurrentUser, error::ApiError};

use super::repository;

// ---------------------------------------------------------------------------
// Response types
// ---------------------------------------------------------------------------

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CategorySpendView {
    pub category_id: Option<Uuid>,
    pub category_name: Option<String>,
    /// Absolute value (positive) in minor units.
    pub total_minor: i64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MonthlyCashFlowView {
    /// ISO date string for the first day of the month.
    pub month: String,
    pub income_minor: i64,
    pub expenses_minor: i64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BalanceSnapshotView {
    pub month: String,
    pub balance_minor: i64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DashboardSummary {
    // ── KPIs ──────────────────────────────────────────────────────────────
    /// Current net worth: sum of all visible account balances.
    pub net_worth_minor: i64,
    /// Total income this calendar month (excluding transfers).
    pub income_this_month_minor: i64,
    /// Total expenses this calendar month (positive value, excluding transfers).
    pub expenses_this_month_minor: i64,
    /// (income - |expenses|) / income × 100, or null if income is zero.
    pub savings_rate_percent: Option<f64>,
    // ── Charts ────────────────────────────────────────────────────────────
    /// Last 6 months of income vs. expenses.
    pub cash_flow: Vec<MonthlyCashFlowView>,
    /// Top spending categories this month.
    pub spending_by_category: Vec<CategorySpendView>,
    /// Net worth at end of each of the last 12 months.
    pub balance_history: Vec<BalanceSnapshotView>,
    // ── Meta ──────────────────────────────────────────────────────────────
    pub currency: String,
}

// ---------------------------------------------------------------------------
// Handler
// ---------------------------------------------------------------------------

pub async fn summary(
    State(state): State<AppState>,
    current: CurrentUser,
) -> Result<Json<DashboardSummary>, ApiError> {
    let now = Utc::now().date_naive();
    let month_start = NaiveDate::from_ymd_opt(now.year(), now.month(), 1).unwrap_or(now);
    let next_month_start = if now.month() == 12 {
        NaiveDate::from_ymd_opt(now.year() + 1, 1, 1)
    } else {
        NaiveDate::from_ymd_opt(now.year(), now.month() + 1, 1)
    }
    .unwrap_or(now);
    let month_end = next_month_start.pred_opt().unwrap_or(now);

    let hid = current.household.id;
    let uid = current.user.id;

    // Run all queries concurrently.
    let (net_worth, (income, expenses_raw), by_category, cash_flow, balance_hist) = tokio::try_join!(
        repository::net_worth(&state.db, hid, uid),
        repository::monthly_totals(&state.db, hid, uid, month_start, month_end),
        repository::spending_by_category(&state.db, hid, uid, month_start, month_end),
        repository::monthly_cash_flow(&state.db, hid, uid, 6),
        repository::balance_history(&state.db, hid, uid, 12),
    )?;

    let expenses_minor = expenses_raw.unsigned_abs() as i64;
    let savings_rate_percent = if income > 0 {
        let saved = income - expenses_minor;
        Some((saved as f64 / income as f64) * 100.0)
    } else {
        None
    };

    Ok(Json(DashboardSummary {
        net_worth_minor: net_worth,
        income_this_month_minor: income,
        expenses_this_month_minor: expenses_minor,
        savings_rate_percent,
        cash_flow: cash_flow
            .into_iter()
            .map(|r| MonthlyCashFlowView {
                month: r.month.to_string(),
                income_minor: r.income,
                expenses_minor: r.expenses,
            })
            .collect(),
        spending_by_category: by_category
            .into_iter()
            .map(|r| CategorySpendView {
                category_id: r.category_id,
                category_name: r.category_name,
                total_minor: r.total_minor.unsigned_abs() as i64,
            })
            .collect(),
        balance_history: balance_hist
            .into_iter()
            .map(|r| BalanceSnapshotView {
                month: r.month.to_string(),
                balance_minor: r.balance_minor,
            })
            .collect(),
        currency: current.household.base_currency.clone(),
    }))
}
