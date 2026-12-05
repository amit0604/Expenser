use chrono::{DateTime, NaiveDate, Utc};
use sqlx::{PgPool, Postgres, Transaction};
use uuid::Uuid;

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct BudgetRow {
    pub id: Uuid,
    pub household_id: Uuid,
    pub owner_user_id: Option<Uuid>,
    pub category_id: Uuid,
    pub period_month: NaiveDate,
    pub limit_minor: i64,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// Budget with the amount spent so far for the period (from transactions).
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct BudgetWithSpend {
    pub id: Uuid,
    pub household_id: Uuid,
    pub owner_user_id: Option<Uuid>,
    pub category_id: Uuid,
    pub category_name: Option<String>,
    pub period_month: NaiveDate,
    pub limit_minor: i64,
    pub spent_minor: i64,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// List budgets visible to the viewer for a given month.
/// A viewer sees:
///   - shared budgets (owner_user_id IS NULL)
///   - their own personal budgets
///
/// Spending respects the privacy matrix:
///   - shared budgets aggregate household-visible accounts only
///   - personal budgets aggregate accounts the owner can access
///
/// A private account owned by another member never contributes to a shared
/// budget or to the viewer's personal budget.
pub async fn list_budgets(
    pool: &PgPool,
    household_id: Uuid,
    viewer_user_id: Uuid,
    period_month: NaiveDate,
) -> Result<Vec<BudgetWithSpend>, sqlx::Error> {
    sqlx::query_as::<_, BudgetWithSpend>(
        r#"
        SELECT
            b.id, b.household_id, b.owner_user_id, b.category_id,
            c.name AS category_name,
            b.period_month, b.limit_minor,
            COALESCE(ABS(SUM(
                CASE WHEN t.booked_at BETWEEN b.period_month
                                          AND (b.period_month + '1 month'::interval - '1 day'::interval)::date
                     AND t.amount_minor < 0
                     AND t.transfer_group_id IS NULL
                THEN t.amount_minor ELSE 0 END
            )), 0)::BIGINT AS spent_minor,
            b.created_at, b.updated_at
        FROM budgets b
        JOIN categories c
          ON c.id = b.category_id
         AND c.household_id = b.household_id
        LEFT JOIN transactions t
          ON t.category_id = b.category_id
         AND t.household_id = b.household_id
         AND EXISTS (
             SELECT 1
             FROM accounts a
             WHERE a.id = t.account_id
               AND a.household_id = b.household_id
               AND (
                   (b.owner_user_id IS NULL AND a.visibility = 'household')
                   OR (
                       b.owner_user_id IS NOT NULL
                       AND (a.owner_user_id = b.owner_user_id OR a.visibility = 'household')
                   )
               )
         )
        WHERE b.household_id = $1
          AND b.period_month = $3
          AND (b.owner_user_id IS NULL OR b.owner_user_id = $2)
        GROUP BY b.id, c.name
        ORDER BY c.name ASC
        "#,
    )
    .bind(household_id)
    .bind(viewer_user_id)
    .bind(period_month)
    .fetch_all(pool)
    .await
}

pub struct CreateBudget {
    pub household_id: Uuid,
    pub owner_user_id: Option<Uuid>,
    pub category_id: Uuid,
    pub period_month: NaiveDate,
    pub limit_minor: i64,
}

pub async fn upsert_budget(
    tx: &mut Transaction<'_, Postgres>,
    input: CreateBudget,
) -> Result<BudgetRow, sqlx::Error> {
    sqlx::query_as::<_, BudgetRow>(
        r#"
        INSERT INTO budgets (household_id, owner_user_id, category_id, period_month, limit_minor)
        VALUES ($1, $2, $3, $4, $5)
        ON CONFLICT (household_id, owner_user_id, category_id, period_month)
        DO UPDATE SET limit_minor = EXCLUDED.limit_minor, updated_at = now()
        RETURNING *
        "#,
    )
    .bind(input.household_id)
    .bind(input.owner_user_id)
    .bind(input.category_id)
    .bind(input.period_month)
    .bind(input.limit_minor)
    .fetch_one(&mut **tx)
    .await
}

pub async fn delete_budget(
    tx: &mut Transaction<'_, Postgres>,
    budget_id: Uuid,
    household_id: Uuid,
    viewer_user_id: Uuid,
    can_manage_shared: bool,
) -> Result<bool, sqlx::Error> {
    let rows = sqlx::query(
        r#"
        DELETE FROM budgets
        WHERE id = $1
          AND household_id = $2
          AND (
            owner_user_id = $3
            OR (owner_user_id IS NULL AND $4)
          )
        "#,
    )
    .bind(budget_id)
    .bind(household_id)
    .bind(viewer_user_id)
    .bind(can_manage_shared)
    .execute(&mut **tx)
    .await?
    .rows_affected();
    Ok(rows > 0)
}
