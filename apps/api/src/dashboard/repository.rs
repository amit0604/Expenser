//! Dashboard query layer.
//!
//! All queries are scoped to what the requesting user can see (privacy matrix):
//! - personal balances include only accounts the viewer owns or that are
//!   household-visible.
//! - transfers (`transfer_group_id IS NOT NULL`) are excluded from
//!   income/expense totals.

use chrono::NaiveDate;
use sqlx::PgPool;
use uuid::Uuid;

// ---------------------------------------------------------------------------
// Net worth
// ---------------------------------------------------------------------------

/// Total balance across all accounts visible to the viewer.
/// = SUM(opening_balance_minor + transactions) for each visible account.
pub async fn net_worth(
    pool: &PgPool,
    household_id: Uuid,
    viewer_user_id: Uuid,
) -> Result<i64, sqlx::Error> {
    let total: Option<i64> = sqlx::query_scalar(
        r#"
        SELECT COALESCE(SUM(
            a.opening_balance_minor + COALESCE(
                (SELECT SUM(t.amount_minor)
                 FROM transactions t
                 WHERE t.account_id = a.id),
                0
            )
        ), 0)::BIGINT
        FROM accounts a
        WHERE a.household_id = $1
          AND (a.owner_user_id = $2 OR a.visibility = 'household')
          AND NOT a.is_archived
        "#,
    )
    .bind(household_id)
    .bind(viewer_user_id)
    .fetch_one(pool)
    .await?;

    Ok(total.unwrap_or(0))
}

// ---------------------------------------------------------------------------
// Monthly income & expenses
// ---------------------------------------------------------------------------

/// (income_minor, expenses_minor) for the given calendar month.
/// Transfers are excluded. Income = positive amounts; expenses = negative.
pub async fn monthly_totals(
    pool: &PgPool,
    household_id: Uuid,
    viewer_user_id: Uuid,
    month_start: NaiveDate, // first day of the month
    month_end: NaiveDate,   // last day of the month (inclusive)
) -> Result<(i64, i64), sqlx::Error> {
    #[derive(sqlx::FromRow)]
    struct Row {
        income: Option<i64>,
        expenses: Option<i64>,
    }

    let row = sqlx::query_as::<_, Row>(
        r#"
        SELECT
            COALESCE(SUM(CASE WHEN t.amount_minor > 0 THEN t.amount_minor ELSE 0 END), 0)::BIGINT AS income,
            COALESCE(SUM(CASE WHEN t.amount_minor < 0 THEN t.amount_minor ELSE 0 END), 0)::BIGINT AS expenses
        FROM transactions t
        JOIN accounts a ON a.id = t.account_id
        WHERE t.household_id = $1
          AND (a.owner_user_id = $2 OR a.visibility = 'household')
          AND t.booked_at BETWEEN $3 AND $4
          AND t.transfer_group_id IS NULL
        "#,
    )
    .bind(household_id)
    .bind(viewer_user_id)
    .bind(month_start)
    .bind(month_end)
    .fetch_one(pool)
    .await?;

    Ok((row.income.unwrap_or(0), row.expenses.unwrap_or(0)))
}

// ---------------------------------------------------------------------------
// Spending by category
// ---------------------------------------------------------------------------

#[derive(Debug, sqlx::FromRow)]
pub struct CategorySpend {
    pub category_id: Option<Uuid>,
    pub category_name: Option<String>,
    pub total_minor: i64,
}

/// Top spending categories for the given date range (expenses only, no transfers).
pub async fn spending_by_category(
    pool: &PgPool,
    household_id: Uuid,
    viewer_user_id: Uuid,
    from: NaiveDate,
    to: NaiveDate,
) -> Result<Vec<CategorySpend>, sqlx::Error> {
    sqlx::query_as::<_, CategorySpend>(
        r#"
        SELECT
            t.category_id,
            c.name AS category_name,
            COALESCE(SUM(t.amount_minor), 0)::BIGINT AS total_minor
        FROM transactions t
        JOIN accounts a ON a.id = t.account_id
        LEFT JOIN categories c ON c.id = t.category_id
        WHERE t.household_id = $1
          AND (a.owner_user_id = $2 OR a.visibility = 'household')
          AND t.booked_at BETWEEN $3 AND $4
          AND t.amount_minor < 0
          AND t.transfer_group_id IS NULL
        GROUP BY t.category_id, c.name
        ORDER BY SUM(t.amount_minor) ASC
        LIMIT 10
        "#,
    )
    .bind(household_id)
    .bind(viewer_user_id)
    .bind(from)
    .bind(to)
    .fetch_all(pool)
    .await
}

// ---------------------------------------------------------------------------
// Cash flow history (monthly buckets for the last N months)
// ---------------------------------------------------------------------------

#[derive(Debug, sqlx::FromRow)]
pub struct MonthlyCashFlow {
    pub month: NaiveDate, // first day of the month
    pub income: i64,
    pub expenses: i64,
}

pub async fn monthly_cash_flow(
    pool: &PgPool,
    household_id: Uuid,
    viewer_user_id: Uuid,
    months: i32,
) -> Result<Vec<MonthlyCashFlow>, sqlx::Error> {
    sqlx::query_as::<_, MonthlyCashFlow>(
        r#"
        SELECT
            date_trunc('month', t.booked_at)::date AS month,
            COALESCE(SUM(CASE WHEN t.amount_minor > 0 THEN t.amount_minor ELSE 0 END), 0)::BIGINT AS income,
            COALESCE(SUM(CASE WHEN t.amount_minor < 0 THEN ABS(t.amount_minor) ELSE 0 END), 0)::BIGINT AS expenses
        FROM transactions t
        JOIN accounts a ON a.id = t.account_id
        WHERE t.household_id = $1
          AND (a.owner_user_id = $2 OR a.visibility = 'household')
          AND t.booked_at >= date_trunc('month', now()) - ($3 || ' months')::interval
          AND t.transfer_group_id IS NULL
        GROUP BY date_trunc('month', t.booked_at)
        ORDER BY month ASC
        "#,
    )
    .bind(household_id)
    .bind(viewer_user_id)
    .bind(months)
    .fetch_all(pool)
    .await
}

// ---------------------------------------------------------------------------
// Balance history (monthly snapshots)
// ---------------------------------------------------------------------------

#[derive(Debug, sqlx::FromRow)]
pub struct BalanceSnapshot {
    pub month: NaiveDate,
    pub balance_minor: i64,
}

/// Net worth at the end of each calendar month for the past N months.
pub async fn balance_history(
    pool: &PgPool,
    household_id: Uuid,
    viewer_user_id: Uuid,
    months: i32,
) -> Result<Vec<BalanceSnapshot>, sqlx::Error> {
    // For each month generate a row: opening balances + all transactions up to
    // end of that month. This is O(months × accounts) but correct and simple.
    sqlx::query_as::<_, BalanceSnapshot>(
        r#"
        WITH months AS (
            SELECT generate_series(
                date_trunc('month', now()) - ($3 || ' months')::interval,
                date_trunc('month', now()),
                '1 month'::interval
            )::date AS month_start
        ),
        visible_accounts AS (
            SELECT a.id, a.opening_balance_minor
            FROM accounts a
            WHERE a.household_id = $1
              AND (a.owner_user_id = $2 OR a.visibility = 'household')
              AND NOT a.is_archived
        )
        SELECT
            m.month_start AS month,
            (
                (
                    SELECT COALESCE(SUM(va.opening_balance_minor), 0)
                    FROM visible_accounts va
                ) + COALESCE((
                    SELECT SUM(t.amount_minor)
                    FROM transactions t
                    JOIN visible_accounts va ON va.id = t.account_id
                    WHERE t.booked_at <= (m.month_start + '1 month'::interval - '1 day'::interval)::date
                ), 0)
            )::BIGINT AS balance_minor
        FROM months m
        ORDER BY m.month_start ASC
        "#,
    )
    .bind(household_id)
    .bind(viewer_user_id)
    .bind(months)
    .fetch_all(pool)
    .await
}
