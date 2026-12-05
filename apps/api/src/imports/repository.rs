use chrono::{DateTime, Utc};
use serde_json::Value;
use sqlx::{PgPool, Postgres, Transaction};
use uuid::Uuid;

// ---------------------------------------------------------------------------
// Import profiles
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct ImportProfileRow {
    pub id: Uuid,
    pub household_id: Uuid,
    pub name: String,
    pub delimiter: String,
    pub date_format: String,
    pub decimal_separator: String,
    pub column_map: Value,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

pub async fn list_profiles(
    pool: &PgPool,
    household_id: Uuid,
) -> Result<Vec<ImportProfileRow>, sqlx::Error> {
    sqlx::query_as::<_, ImportProfileRow>(
        r#"
        SELECT * FROM import_profiles
        WHERE household_id = $1
        ORDER BY name ASC
        "#,
    )
    .bind(household_id)
    .fetch_all(pool)
    .await
}

pub async fn get_profile(
    pool: &PgPool,
    profile_id: Uuid,
    household_id: Uuid,
) -> Result<Option<ImportProfileRow>, sqlx::Error> {
    sqlx::query_as::<_, ImportProfileRow>(
        r#"
        SELECT * FROM import_profiles
        WHERE id = $1 AND household_id = $2
        "#,
    )
    .bind(profile_id)
    .bind(household_id)
    .fetch_optional(pool)
    .await
}

pub struct UpsertProfile {
    pub household_id: Uuid,
    pub name: String,
    pub delimiter: String,
    pub date_format: String,
    pub decimal_separator: String,
    pub column_map: Value,
}

pub async fn create_profile(
    tx: &mut Transaction<'_, Postgres>,
    input: UpsertProfile,
) -> Result<ImportProfileRow, sqlx::Error> {
    sqlx::query_as::<_, ImportProfileRow>(
        r#"
        INSERT INTO import_profiles (household_id, name, delimiter, date_format, decimal_separator, column_map)
        VALUES ($1, $2, $3, $4, $5, $6)
        RETURNING *
        "#,
    )
    .bind(input.household_id)
    .bind(input.name)
    .bind(input.delimiter)
    .bind(input.date_format)
    .bind(input.decimal_separator)
    .bind(input.column_map)
    .fetch_one(&mut **tx)
    .await
}

pub async fn update_profile(
    tx: &mut Transaction<'_, Postgres>,
    profile_id: Uuid,
    household_id: Uuid,
    input: UpsertProfile,
) -> Result<Option<ImportProfileRow>, sqlx::Error> {
    sqlx::query_as::<_, ImportProfileRow>(
        r#"
        UPDATE import_profiles
        SET name              = $3,
            delimiter         = $4,
            date_format       = $5,
            decimal_separator = $6,
            column_map        = $7,
            updated_at        = now()
        WHERE id = $1 AND household_id = $2
        RETURNING *
        "#,
    )
    .bind(profile_id)
    .bind(household_id)
    .bind(input.name)
    .bind(input.delimiter)
    .bind(input.date_format)
    .bind(input.decimal_separator)
    .bind(input.column_map)
    .fetch_optional(&mut **tx)
    .await
}

pub async fn delete_profile(
    tx: &mut Transaction<'_, Postgres>,
    profile_id: Uuid,
    household_id: Uuid,
) -> Result<bool, sqlx::Error> {
    let rows = sqlx::query("DELETE FROM import_profiles WHERE id = $1 AND household_id = $2")
        .bind(profile_id)
        .bind(household_id)
        .execute(&mut **tx)
        .await?
        .rows_affected();
    Ok(rows > 0)
}

// ---------------------------------------------------------------------------
// Import batches
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct ImportBatchRow {
    pub id: Uuid,
    pub household_id: Uuid,
    pub account_id: Uuid,
    pub source: String,
    pub filename: Option<String>,
    pub profile_id: Option<Uuid>,
    pub status: String,
    pub row_count: i32,
    pub imported_count: i32,
    pub skipped_count: i32,
    pub error_message: Option<String>,
    pub created_by: Option<Uuid>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

pub async fn create_batch(
    tx: &mut Transaction<'_, Postgres>,
    household_id: Uuid,
    account_id: Uuid,
    filename: Option<String>,
    profile_id: Option<Uuid>,
    created_by: Option<Uuid>,
) -> Result<ImportBatchRow, sqlx::Error> {
    sqlx::query_as::<_, ImportBatchRow>(
        r#"
        INSERT INTO import_batches (household_id, account_id, filename, profile_id, created_by)
        VALUES ($1, $2, $3, $4, $5)
        RETURNING *
        "#,
    )
    .bind(household_id)
    .bind(account_id)
    .bind(filename)
    .bind(profile_id)
    .bind(created_by)
    .fetch_one(&mut **tx)
    .await
}

pub async fn update_batch_status(
    tx: &mut Transaction<'_, Postgres>,
    batch_id: Uuid,
    status: &str,
    row_count: i32,
    imported_count: i32,
    skipped_count: i32,
    error_message: Option<&str>,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        r#"
        UPDATE import_batches
        SET status         = $2,
            row_count      = $3,
            imported_count = $4,
            skipped_count  = $5,
            error_message  = $6,
            updated_at     = now()
        WHERE id = $1
        "#,
    )
    .bind(batch_id)
    .bind(status)
    .bind(row_count)
    .bind(imported_count)
    .bind(skipped_count)
    .bind(error_message)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// Batches whose target account is visible to the viewer.
pub async fn list_batches(
    pool: &PgPool,
    household_id: Uuid,
    viewer_user_id: Uuid,
) -> Result<Vec<ImportBatchRow>, sqlx::Error> {
    sqlx::query_as::<_, ImportBatchRow>(
        r#"
        SELECT b.* FROM import_batches b
        JOIN accounts a ON a.id = b.account_id AND a.household_id = b.household_id
        WHERE b.household_id = $1
          AND (a.owner_user_id = $2 OR a.visibility = 'household')
        ORDER BY b.created_at DESC
        LIMIT 50
        "#,
    )
    .bind(household_id)
    .bind(viewer_user_id)
    .fetch_all(pool)
    .await
}

/// A batch is only returned when its target account is visible to the viewer.
pub async fn get_batch(
    pool: &PgPool,
    batch_id: Uuid,
    household_id: Uuid,
    viewer_user_id: Uuid,
) -> Result<Option<ImportBatchRow>, sqlx::Error> {
    sqlx::query_as::<_, ImportBatchRow>(
        r#"
        SELECT b.* FROM import_batches b
        JOIN accounts a ON a.id = b.account_id AND a.household_id = b.household_id
        WHERE b.id = $1
          AND b.household_id = $2
          AND (a.owner_user_id = $3 OR a.visibility = 'household')
        "#,
    )
    .bind(batch_id)
    .bind(household_id)
    .bind(viewer_user_id)
    .fetch_optional(pool)
    .await
}

// ---------------------------------------------------------------------------
// Categorization rules
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct CategorizationRuleRow {
    pub id: Uuid,
    pub household_id: Uuid,
    pub match_field: String,
    pub match_type: String,
    pub pattern: String,
    pub category_id: Uuid,
    pub priority: i32,
    pub is_active: bool,
    pub created_at: DateTime<Utc>,
}

pub async fn list_rules(
    pool: &PgPool,
    household_id: Uuid,
) -> Result<Vec<CategorizationRuleRow>, sqlx::Error> {
    sqlx::query_as::<_, CategorizationRuleRow>(
        r#"
        SELECT * FROM categorization_rules
        WHERE household_id = $1 AND is_active = TRUE
        ORDER BY priority ASC, created_at ASC
        "#,
    )
    .bind(household_id)
    .fetch_all(pool)
    .await
}

/// Apply rules to a payee/description string, returning the first matching category.
pub fn apply_rules(
    rules: &[CategorizationRuleRow],
    payee: Option<&str>,
    notes: Option<&str>,
) -> Option<Uuid> {
    for rule in rules {
        let field_value = match rule.match_field.as_str() {
            "payee" => payee.unwrap_or(""),
            "notes" | "description" => notes.unwrap_or(""),
            _ => continue,
        };
        let field_lower = field_value.to_lowercase();
        let pattern_lower = rule.pattern.to_lowercase();
        let matched = match rule.match_type.as_str() {
            "contains" => field_lower.contains(&pattern_lower),
            "starts_with" => field_lower.starts_with(&pattern_lower),
            "exact" => field_lower == pattern_lower,
            "regex" => {
                // Simple: use contains as fallback if regex parsing is not available.
                field_lower.contains(&pattern_lower)
            }
            _ => false,
        };
        if matched {
            return Some(rule.category_id);
        }
    }
    None
}
