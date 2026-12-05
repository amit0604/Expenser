//! Household-scoping guards for client-supplied UUID references.
//!
//! Every handler that accepts an account or category id from the client must
//! run it through one of these helpers. A foreign, hidden or non-existent id
//! all produce the same `404 not_found`, so responses are not an oracle for
//! other households' data.

use sqlx::PgPool;
use uuid::Uuid;

use crate::error::ApiError;

/// The account must belong to `household_id` and be visible to `viewer_user_id`
/// (owned by the viewer, or shared with the household).
pub async fn require_visible_account(
    pool: &PgPool,
    account_id: Uuid,
    household_id: Uuid,
    viewer_user_id: Uuid,
) -> Result<(), ApiError> {
    let ok: bool = sqlx::query_scalar(
        r#"
        SELECT EXISTS (
            SELECT 1 FROM accounts
            WHERE id = $1
              AND household_id = $2
              AND (owner_user_id = $3 OR visibility = 'household')
        )
        "#,
    )
    .bind(account_id)
    .bind(household_id)
    .bind(viewer_user_id)
    .fetch_one(pool)
    .await?;
    if ok {
        Ok(())
    } else {
        Err(ApiError::not_found())
    }
}

pub async fn require_visible_account_opt(
    pool: &PgPool,
    account_id: Option<Uuid>,
    household_id: Uuid,
    viewer_user_id: Uuid,
) -> Result<(), ApiError> {
    match account_id {
        Some(id) => require_visible_account(pool, id, household_id, viewer_user_id).await,
        None => Ok(()),
    }
}

/// Every category id must belong to `household_id`.
pub async fn require_categories(
    pool: &PgPool,
    category_ids: &[Uuid],
    household_id: Uuid,
) -> Result<(), ApiError> {
    let mut unique: Vec<Uuid> = category_ids.to_vec();
    unique.sort_unstable();
    unique.dedup();
    if unique.is_empty() {
        return Ok(());
    }
    let found: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM categories WHERE household_id = $1 AND id = ANY($2)",
    )
    .bind(household_id)
    .bind(&unique)
    .fetch_one(pool)
    .await?;
    if found == unique.len() as i64 {
        Ok(())
    } else {
        Err(ApiError::not_found())
    }
}

pub async fn require_category_opt(
    pool: &PgPool,
    category_id: Option<Uuid>,
    household_id: Uuid,
) -> Result<(), ApiError> {
    match category_id {
        Some(id) => require_categories(pool, &[id], household_id).await,
        None => Ok(()),
    }
}
