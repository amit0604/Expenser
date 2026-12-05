use chrono::{DateTime, Datelike, Duration, NaiveDate, Utc};
use sqlx::{PgPool, Postgres, Transaction};
use uuid::Uuid;

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct RecurringRuleRow {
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
    pub next_due: NaiveDate,
    pub end_date: Option<NaiveDate>,
    pub auto_post: bool,
    pub is_active: bool,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

pub async fn list_rules(
    pool: &PgPool,
    household_id: Uuid,
    viewer_user_id: Uuid,
) -> Result<Vec<RecurringRuleRow>, sqlx::Error> {
    sqlx::query_as::<_, RecurringRuleRow>(
        r#"
        SELECT
            r.id,
            r.household_id,
            r.owner_user_id,
            CASE
                WHEN a.id IS NOT NULL THEN r.account_id
                ELSE NULL
            END AS account_id,
            r.category_id,
            r.name,
            r.payee,
            r.amount_minor,
            r.currency,
            r.frequency,
            r.next_due,
            r.end_date,
            r.auto_post,
            r.is_active,
            r.created_at,
            r.updated_at
        FROM recurring_rules r
        LEFT JOIN accounts a
          ON a.id = r.account_id
         AND a.household_id = r.household_id
         AND (a.owner_user_id = $2 OR a.visibility = 'household')
        WHERE r.household_id = $1
          AND (r.owner_user_id IS NULL OR r.owner_user_id = $2)
          AND r.is_active = TRUE
        ORDER BY r.next_due ASC
        "#,
    )
    .bind(household_id)
    .bind(viewer_user_id)
    .fetch_all(pool)
    .await
}

/// Upcoming bills due within the next N days.
pub async fn upcoming_bills(
    pool: &PgPool,
    household_id: Uuid,
    viewer_user_id: Uuid,
    within_days: i32,
) -> Result<Vec<RecurringRuleRow>, sqlx::Error> {
    let today = Utc::now().date_naive();
    let horizon = today + Duration::days(within_days as i64);

    sqlx::query_as::<_, RecurringRuleRow>(
        r#"
        SELECT
            r.id,
            r.household_id,
            r.owner_user_id,
            CASE
                WHEN a.id IS NOT NULL THEN r.account_id
                ELSE NULL
            END AS account_id,
            r.category_id,
            r.name,
            r.payee,
            r.amount_minor,
            r.currency,
            r.frequency,
            r.next_due,
            r.end_date,
            r.auto_post,
            r.is_active,
            r.created_at,
            r.updated_at
        FROM recurring_rules r
        LEFT JOIN accounts a
          ON a.id = r.account_id
         AND a.household_id = r.household_id
         AND (a.owner_user_id = $2 OR a.visibility = 'household')
        WHERE r.household_id = $1
          AND (r.owner_user_id IS NULL OR r.owner_user_id = $2)
          AND r.is_active = TRUE
          AND r.next_due BETWEEN $3 AND $4
        ORDER BY r.next_due ASC
        "#,
    )
    .bind(household_id)
    .bind(viewer_user_id)
    .bind(today)
    .bind(horizon)
    .fetch_all(pool)
    .await
}

pub struct CreateRule {
    pub household_id: Uuid,
    pub owner_user_id: Option<Uuid>,
    pub account_id: Option<Uuid>,
    pub category_id: Option<Uuid>,
    pub name: String,
    pub payee: Option<String>,
    pub amount_minor: i64,
    pub currency: String,
    pub frequency: String,
    pub next_due: NaiveDate,
    pub end_date: Option<NaiveDate>,
    pub auto_post: bool,
}

pub async fn create_rule(
    tx: &mut Transaction<'_, Postgres>,
    input: CreateRule,
) -> Result<RecurringRuleRow, sqlx::Error> {
    sqlx::query_as::<_, RecurringRuleRow>(
        r#"
        INSERT INTO recurring_rules (
            household_id, owner_user_id, account_id, category_id, name, payee,
            amount_minor, currency, frequency, next_due, end_date, auto_post
        )
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12)
        RETURNING *
        "#,
    )
    .bind(input.household_id)
    .bind(input.owner_user_id)
    .bind(input.account_id)
    .bind(input.category_id)
    .bind(input.name)
    .bind(input.payee)
    .bind(input.amount_minor)
    .bind(input.currency)
    .bind(input.frequency)
    .bind(input.next_due)
    .bind(input.end_date)
    .bind(input.auto_post)
    .fetch_one(&mut **tx)
    .await
}

pub async fn delete_rule(
    tx: &mut Transaction<'_, Postgres>,
    rule_id: Uuid,
    household_id: Uuid,
    viewer_user_id: Uuid,
    can_manage_shared: bool,
) -> Result<bool, sqlx::Error> {
    let rows = sqlx::query(
        r#"
        DELETE FROM recurring_rules
        WHERE id = $1
          AND household_id = $2
          AND (
            owner_user_id = $3
            OR (owner_user_id IS NULL AND $4)
          )
        "#,
    )
    .bind(rule_id)
    .bind(household_id)
    .bind(viewer_user_id)
    .bind(can_manage_shared)
    .execute(&mut **tx)
    .await?
    .rows_affected();
    Ok(rows > 0)
}

/// Advance `next_due` by one frequency period.
pub fn advance_next_due(current: NaiveDate, frequency: &str) -> NaiveDate {
    match frequency {
        "daily" => current + Duration::days(1),
        "weekly" => current + Duration::weeks(1),
        "biweekly" => current + Duration::weeks(2),
        "quarterly" => add_months(current, 3),
        "yearly" => add_months(current, 12),
        _ => add_months(current, 1), // monthly default
    }
}

fn add_months(date: NaiveDate, months: u32) -> NaiveDate {
    let mut month = date.month() + months;
    let mut year = date.year();
    while month > 12 {
        month -= 12;
        year += 1;
    }
    // Clamp to last day of the month.
    let days_in_month = days_in(year, month);
    let day = date.day().min(days_in_month);
    NaiveDate::from_ymd_opt(year, month, day).unwrap_or(date)
}

fn days_in(year: i32, month: u32) -> u32 {
    if month == 12 {
        NaiveDate::from_ymd_opt(year + 1, 1, 1)
    } else {
        NaiveDate::from_ymd_opt(year, month + 1, 1)
    }
    .and_then(|d| d.pred_opt())
    .map(|d| d.day())
    .unwrap_or(28)
}
