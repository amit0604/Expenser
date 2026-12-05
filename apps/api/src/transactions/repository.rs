use chrono::{DateTime, NaiveDate, Utc};
use sqlx::{PgPool, Postgres, Transaction};
use uuid::Uuid;

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct TransactionRow {
    pub id: Uuid,
    pub household_id: Uuid,
    pub account_id: Uuid,
    pub booked_at: NaiveDate,
    pub amount_minor: i64,
    pub currency: String,
    pub category_id: Option<Uuid>,
    pub payee: Option<String>,
    pub notes: Option<String>,
    pub transfer_group_id: Option<Uuid>,
    pub import_batch_id: Option<Uuid>,
    pub external_id: Option<String>,
    pub dedupe_hash: Option<String>,
    pub created_by: Option<Uuid>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

pub struct ListTransactionsFilter {
    pub household_id: Uuid,
    pub viewer_user_id: Uuid,
    /// Restrict to a single account (must be visible to viewer).
    pub account_id: Option<Uuid>,
    pub limit: i64,
    pub offset: i64,
}

/// Returns transactions the viewer can see, most recent first.
/// Visibility is enforced via account ownership / visibility.
pub async fn list_transactions(
    pool: &PgPool,
    filter: ListTransactionsFilter,
) -> Result<Vec<TransactionRow>, sqlx::Error> {
    sqlx::query_as::<_, TransactionRow>(
        r#"
        SELECT t.*
        FROM transactions t
        JOIN accounts a ON a.id = t.account_id
        WHERE t.household_id = $1
          AND (a.owner_user_id = $2 OR a.visibility = 'household')
          AND ($3::uuid IS NULL OR t.account_id = $3)
        ORDER BY t.booked_at DESC, t.created_at DESC
        LIMIT $4 OFFSET $5
        "#,
    )
    .bind(filter.household_id)
    .bind(filter.viewer_user_id)
    .bind(filter.account_id)
    .bind(filter.limit)
    .bind(filter.offset)
    .fetch_all(pool)
    .await
}

pub async fn count_transactions(
    pool: &PgPool,
    household_id: Uuid,
    viewer_user_id: Uuid,
    account_id: Option<Uuid>,
) -> Result<i64, sqlx::Error> {
    sqlx::query_scalar::<_, i64>(
        r#"
        SELECT COUNT(*)
        FROM transactions t
        JOIN accounts a ON a.id = t.account_id
        WHERE t.household_id = $1
          AND (a.owner_user_id = $2 OR a.visibility = 'household')
          AND ($3::uuid IS NULL OR t.account_id = $3)
        "#,
    )
    .bind(household_id)
    .bind(viewer_user_id)
    .bind(account_id)
    .fetch_one(pool)
    .await
}

pub async fn get_transaction(
    pool: &PgPool,
    transaction_id: Uuid,
    household_id: Uuid,
    viewer_user_id: Uuid,
) -> Result<Option<TransactionRow>, sqlx::Error> {
    sqlx::query_as::<_, TransactionRow>(
        r#"
        SELECT t.*
        FROM transactions t
        JOIN accounts a ON a.id = t.account_id
        WHERE t.id = $1
          AND t.household_id = $2
          AND (a.owner_user_id = $3 OR a.visibility = 'household')
        "#,
    )
    .bind(transaction_id)
    .bind(household_id)
    .bind(viewer_user_id)
    .fetch_optional(pool)
    .await
}

pub struct CreateTransaction {
    pub household_id: Uuid,
    pub account_id: Uuid,
    pub booked_at: NaiveDate,
    pub amount_minor: i64,
    pub currency: String,
    pub category_id: Option<Uuid>,
    pub payee: Option<String>,
    pub notes: Option<String>,
    pub transfer_group_id: Option<Uuid>,
    pub created_by: Option<Uuid>,
}

pub async fn create_transaction(
    tx: &mut Transaction<'_, Postgres>,
    input: CreateTransaction,
) -> Result<TransactionRow, sqlx::Error> {
    sqlx::query_as::<_, TransactionRow>(
        r#"
        INSERT INTO transactions (
            household_id, account_id, booked_at, amount_minor, currency,
            category_id, payee, notes, transfer_group_id, created_by
        )
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)
        RETURNING *
        "#,
    )
    .bind(input.household_id)
    .bind(input.account_id)
    .bind(input.booked_at)
    .bind(input.amount_minor)
    .bind(input.currency)
    .bind(input.category_id)
    .bind(input.payee)
    .bind(input.notes)
    .bind(input.transfer_group_id)
    .bind(input.created_by)
    .fetch_one(&mut **tx)
    .await
}

pub struct UpdateTransaction {
    pub booked_at: Option<NaiveDate>,
    pub amount_minor: Option<i64>,
    pub category_id: Option<Option<Uuid>>,
    pub payee: Option<Option<String>>,
    pub notes: Option<Option<String>>,
}

pub async fn update_transaction(
    tx: &mut Transaction<'_, Postgres>,
    transaction_id: Uuid,
    household_id: Uuid,
    viewer_user_id: Uuid,
    input: UpdateTransaction,
) -> Result<Option<TransactionRow>, sqlx::Error> {
    // We need to verify visibility: the viewer must own the account or the
    // account must be household-visible.
    sqlx::query_as::<_, TransactionRow>(
        r#"
        UPDATE transactions t
        SET booked_at    = COALESCE($4, t.booked_at),
            amount_minor = COALESCE($5, t.amount_minor),
            category_id  = CASE WHEN $6 THEN $7 ELSE t.category_id END,
            payee        = CASE WHEN $8 THEN $9 ELSE t.payee END,
            notes        = CASE WHEN $10 THEN $11 ELSE t.notes END,
            updated_at   = now()
        FROM accounts a
        WHERE t.id = $1
          AND t.household_id = $2
          AND t.account_id = a.id
          AND (a.owner_user_id = $3 OR a.visibility = 'household')
        RETURNING t.*
        "#,
    )
    .bind(transaction_id)
    .bind(household_id)
    .bind(viewer_user_id)
    .bind(input.booked_at)
    .bind(input.amount_minor)
    // category_id: pass a flag + value so NULL can be set explicitly
    .bind(input.category_id.is_some())
    .bind(input.category_id.flatten())
    .bind(input.payee.is_some())
    .bind(input.payee.flatten())
    .bind(input.notes.is_some())
    .bind(input.notes.flatten())
    .fetch_optional(&mut **tx)
    .await
}

/// Hard-delete a transaction. Only the account owner may delete.
pub async fn delete_transaction(
    tx: &mut Transaction<'_, Postgres>,
    transaction_id: Uuid,
    household_id: Uuid,
    owner_user_id: Uuid,
) -> Result<bool, sqlx::Error> {
    let rows = sqlx::query(
        r#"
        DELETE FROM transactions t
        USING accounts a
        WHERE t.id = $1
          AND t.household_id = $2
          AND t.account_id = a.id
          AND a.owner_user_id = $3
        "#,
    )
    .bind(transaction_id)
    .bind(household_id)
    .bind(owner_user_id)
    .execute(&mut **tx)
    .await?
    .rows_affected();

    Ok(rows > 0)
}
