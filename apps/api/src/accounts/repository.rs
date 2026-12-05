use chrono::{DateTime, Utc};
use sqlx::{PgPool, Postgres, Transaction};
use uuid::Uuid;

/// The full account row as returned from SELECT queries.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct AccountRow {
    pub id: Uuid,
    pub household_id: Uuid,
    pub owner_user_id: Uuid,
    pub visibility: String,
    pub name: String,
    pub r#type: String,
    pub currency: String,
    pub opening_balance_minor: i64,
    pub institution: Option<String>,
    pub last4: Option<String>,
    pub is_archived: bool,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// Balance is derived: opening_balance_minor + SUM(amount_minor) of non-archived
/// transactions.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct AccountWithBalance {
    pub id: Uuid,
    pub household_id: Uuid,
    pub owner_user_id: Uuid,
    pub visibility: String,
    pub name: String,
    pub r#type: String,
    pub currency: String,
    pub opening_balance_minor: i64,
    pub institution: Option<String>,
    pub last4: Option<String>,
    pub is_archived: bool,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    /// opening_balance_minor + SUM(amount_minor); computed inline in SQL.
    pub balance_minor: i64,
}

/// Returns accounts the requesting user is allowed to see:
///   - owner can see all their own accounts (any visibility)
///   - members can see household-visible accounts owned by others
///   - admins/owners can see all household-visible accounts
///
/// When `include_archived` is false, archived accounts are excluded.
pub async fn list_accounts(
    pool: &PgPool,
    household_id: Uuid,
    viewer_user_id: Uuid,
    include_archived: bool,
) -> Result<Vec<AccountWithBalance>, sqlx::Error> {
    sqlx::query_as::<_, AccountWithBalance>(
        r#"
        SELECT
            a.id, a.household_id, a.owner_user_id, a.visibility,
            a.name, a.type, a.currency, a.opening_balance_minor,
            a.institution, a.last4, a.is_archived, a.created_at, a.updated_at,
            (a.opening_balance_minor + COALESCE(
                (SELECT SUM(t.amount_minor)
                 FROM transactions t
                 WHERE t.account_id = a.id),
                0
            ))::BIGINT AS balance_minor
        FROM accounts a
        WHERE a.household_id = $1
          AND (
              a.owner_user_id = $2
              OR a.visibility = 'household'
          )
          AND ($3 OR NOT a.is_archived)
        ORDER BY a.name ASC
        "#,
    )
    .bind(household_id)
    .bind(viewer_user_id)
    .bind(include_archived)
    .fetch_all(pool)
    .await
}

pub async fn get_account(
    pool: &PgPool,
    account_id: Uuid,
    household_id: Uuid,
    viewer_user_id: Uuid,
) -> Result<Option<AccountWithBalance>, sqlx::Error> {
    sqlx::query_as::<_, AccountWithBalance>(
        r#"
        SELECT
            a.id, a.household_id, a.owner_user_id, a.visibility,
            a.name, a.type, a.currency, a.opening_balance_minor,
            a.institution, a.last4, a.is_archived, a.created_at, a.updated_at,
            (a.opening_balance_minor + COALESCE(
                (SELECT SUM(t.amount_minor)
                 FROM transactions t
                 WHERE t.account_id = a.id),
                0
            ))::BIGINT AS balance_minor
        FROM accounts a
        WHERE a.id = $1
          AND a.household_id = $2
          AND (a.owner_user_id = $3 OR a.visibility = 'household')
        "#,
    )
    .bind(account_id)
    .bind(household_id)
    .bind(viewer_user_id)
    .fetch_optional(pool)
    .await
}

pub struct CreateAccount {
    pub household_id: Uuid,
    pub owner_user_id: Uuid,
    pub visibility: String,
    pub name: String,
    pub account_type: String,
    pub currency: String,
    pub opening_balance_minor: i64,
    pub institution: Option<String>,
    pub last4: Option<String>,
}

pub async fn create_account(
    transaction: &mut Transaction<'_, Postgres>,
    input: CreateAccount,
) -> Result<AccountRow, sqlx::Error> {
    sqlx::query_as::<_, AccountRow>(
        r#"
        INSERT INTO accounts (
            household_id, owner_user_id, visibility, name, type,
            currency, opening_balance_minor, institution, last4
        )
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)
        RETURNING *
        "#,
    )
    .bind(input.household_id)
    .bind(input.owner_user_id)
    .bind(input.visibility)
    .bind(input.name)
    .bind(input.account_type)
    .bind(input.currency)
    .bind(input.opening_balance_minor)
    .bind(input.institution)
    .bind(input.last4)
    .fetch_one(&mut **transaction)
    .await
}

pub struct UpdateAccount {
    pub name: Option<String>,
    pub visibility: Option<String>,
    pub institution: Option<String>,
}

pub async fn update_account(
    transaction: &mut Transaction<'_, Postgres>,
    account_id: Uuid,
    household_id: Uuid,
    owner_user_id: Uuid,
    input: UpdateAccount,
) -> Result<Option<AccountRow>, sqlx::Error> {
    sqlx::query_as::<_, AccountRow>(
        r#"
        UPDATE accounts
        SET name        = COALESCE($4, name),
            visibility  = COALESCE($5, visibility),
            institution = COALESCE($6, institution),
            updated_at  = now()
        WHERE id = $1
          AND household_id = $2
          AND owner_user_id = $3
        RETURNING *
        "#,
    )
    .bind(account_id)
    .bind(household_id)
    .bind(owner_user_id)
    .bind(input.name)
    .bind(input.visibility)
    .bind(input.institution)
    .fetch_optional(&mut **transaction)
    .await
}

pub async fn archive_account(
    transaction: &mut Transaction<'_, Postgres>,
    account_id: Uuid,
    household_id: Uuid,
    owner_user_id: Uuid,
) -> Result<bool, sqlx::Error> {
    let rows = sqlx::query(
        r#"
        UPDATE accounts
        SET is_archived = TRUE, updated_at = now()
        WHERE id = $1
          AND household_id = $2
          AND owner_user_id = $3
        "#,
    )
    .bind(account_id)
    .bind(household_id)
    .bind(owner_user_id)
    .execute(&mut **transaction)
    .await?
    .rows_affected();

    Ok(rows > 0)
}
