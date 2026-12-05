use chrono::{DateTime, NaiveDate, Utc};
use sqlx::{PgPool, Postgres, Transaction};
use uuid::Uuid;

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct GoalRow {
    pub id: Uuid,
    pub household_id: Uuid,
    pub owner_user_id: Option<Uuid>,
    pub name: String,
    pub target_minor: i64,
    pub target_date: Option<NaiveDate>,
    pub account_id: Option<Uuid>,
    pub status: String,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// Goal enriched with current balance from the linked account.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct GoalWithProgress {
    pub id: Uuid,
    pub household_id: Uuid,
    pub owner_user_id: Option<Uuid>,
    pub name: String,
    pub target_minor: i64,
    pub target_date: Option<NaiveDate>,
    pub account_id: Option<Uuid>,
    pub status: String,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    /// Current balance of the linked account (opening + transactions), or 0 if no account linked.
    pub current_minor: i64,
}

pub async fn list_goals(
    pool: &PgPool,
    household_id: Uuid,
    viewer_user_id: Uuid,
) -> Result<Vec<GoalWithProgress>, sqlx::Error> {
    sqlx::query_as::<_, GoalWithProgress>(
        r#"
        SELECT
            g.id, g.household_id, g.owner_user_id, g.name,
            g.target_minor, g.target_date,
            CASE
                WHEN a.id IS NOT NULL THEN g.account_id
                ELSE NULL
            END AS account_id,
            g.status,
            g.created_at, g.updated_at,
            COALESCE(
                a.opening_balance_minor + (
                    SELECT COALESCE(SUM(t.amount_minor), 0)
                    FROM transactions t WHERE t.account_id = a.id
                ),
                0
            )::BIGINT AS current_minor
        FROM goals g
        LEFT JOIN accounts a
          ON a.id = g.account_id
         AND a.household_id = g.household_id
         AND (a.owner_user_id = $2 OR a.visibility = 'household')
         AND (g.owner_user_id IS NOT NULL OR a.visibility = 'household')
        WHERE g.household_id = $1
          AND (g.owner_user_id IS NULL OR g.owner_user_id = $2)
        ORDER BY g.created_at ASC
        "#,
    )
    .bind(household_id)
    .bind(viewer_user_id)
    .fetch_all(pool)
    .await
}

/// Fetch one goal the viewer is allowed to see. Used to apply account-link
/// policy on updates without trusting a client-supplied owner.
pub async fn get_goal(
    pool: &PgPool,
    goal_id: Uuid,
    household_id: Uuid,
    viewer_user_id: Uuid,
) -> Result<Option<GoalRow>, sqlx::Error> {
    sqlx::query_as::<_, GoalRow>(
        r#"
        SELECT *
        FROM goals
        WHERE id = $1
          AND household_id = $2
          AND (owner_user_id IS NULL OR owner_user_id = $3)
        "#,
    )
    .bind(goal_id)
    .bind(household_id)
    .bind(viewer_user_id)
    .fetch_optional(pool)
    .await
}

pub struct CreateGoal {
    pub household_id: Uuid,
    pub owner_user_id: Option<Uuid>,
    pub name: String,
    pub target_minor: i64,
    pub target_date: Option<NaiveDate>,
    pub account_id: Option<Uuid>,
}

pub async fn create_goal(
    tx: &mut Transaction<'_, Postgres>,
    input: CreateGoal,
) -> Result<GoalRow, sqlx::Error> {
    sqlx::query_as::<_, GoalRow>(
        r#"
        INSERT INTO goals (household_id, owner_user_id, name, target_minor, target_date, account_id)
        VALUES ($1, $2, $3, $4, $5, $6)
        RETURNING *
        "#,
    )
    .bind(input.household_id)
    .bind(input.owner_user_id)
    .bind(input.name)
    .bind(input.target_minor)
    .bind(input.target_date)
    .bind(input.account_id)
    .fetch_one(&mut **tx)
    .await
}

pub struct UpdateGoal {
    pub name: Option<String>,
    pub target_minor: Option<i64>,
    pub target_date: Option<Option<NaiveDate>>,
    pub account_id: Option<Option<Uuid>>,
    pub status: Option<String>,
}

pub async fn update_goal(
    tx: &mut Transaction<'_, Postgres>,
    goal_id: Uuid,
    household_id: Uuid,
    viewer_user_id: Uuid,
    can_manage_shared: bool,
    input: UpdateGoal,
) -> Result<Option<GoalRow>, sqlx::Error> {
    sqlx::query_as::<_, GoalRow>(
        r#"
        UPDATE goals
        SET name        = COALESCE($5, name),
            target_minor = COALESCE($6, target_minor),
            target_date  = CASE WHEN $7 THEN $8 ELSE target_date END,
            account_id   = CASE WHEN $9 THEN $10 ELSE account_id END,
            status       = COALESCE($11, status),
            updated_at   = now()
        WHERE id = $1
          AND household_id = $2
          AND (
            owner_user_id = $3
            OR (owner_user_id IS NULL AND $4)
          )
        RETURNING *
        "#,
    )
    .bind(goal_id)
    .bind(household_id)
    .bind(viewer_user_id)
    .bind(can_manage_shared)
    .bind(input.name)
    .bind(input.target_minor)
    .bind(input.target_date.is_some())
    .bind(input.target_date.flatten())
    .bind(input.account_id.is_some())
    .bind(input.account_id.flatten())
    .bind(input.status)
    .fetch_optional(&mut **tx)
    .await
}

pub async fn delete_goal(
    tx: &mut Transaction<'_, Postgres>,
    goal_id: Uuid,
    household_id: Uuid,
    viewer_user_id: Uuid,
    can_manage_shared: bool,
) -> Result<bool, sqlx::Error> {
    let rows = sqlx::query(
        r#"
        DELETE FROM goals
        WHERE id = $1
          AND household_id = $2
          AND (
            owner_user_id = $3
            OR (owner_user_id IS NULL AND $4)
          )
        "#,
    )
    .bind(goal_id)
    .bind(household_id)
    .bind(viewer_user_id)
    .bind(can_manage_shared)
    .execute(&mut **tx)
    .await?
    .rows_affected();
    Ok(rows > 0)
}
