//! Household-scope checks shared by finance handlers.
//!
//! The database enforces the same invariants with composite foreign keys
//! (migration `0007_household_integrity`). These helpers exist so the API
//! returns a clean 404/400 instead of leaking a constraint violation, and so
//! callers can apply the visibility policy before a row is written.

use sqlx::PgPool;
use uuid::Uuid;

use crate::error::ApiError;

/// The fields needed to decide whether an account may be linked to a goal or
/// recurring rule.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct AccountScope {
    pub owner_user_id: Uuid,
    pub visibility: String,
    pub is_archived: bool,
}

/// Reject a category that does not exist in the caller's household.
///
/// Returns 404 rather than 400 so a probe cannot distinguish "foreign" from
/// "missing".
pub async fn ensure_category_in_household(
    pool: &PgPool,
    category_id: Uuid,
    household_id: Uuid,
) -> Result<(), ApiError> {
    let exists: bool = sqlx::query_scalar(
        r#"
        SELECT EXISTS(
            SELECT 1 FROM categories
            WHERE id = $1 AND household_id = $2
        )
        "#,
    )
    .bind(category_id)
    .bind(household_id)
    .fetch_one(pool)
    .await?;

    if exists {
        Ok(())
    } else {
        Err(ApiError::not_found())
    }
}

/// Load an account only when the viewer is allowed to see it.
///
/// Mirrors `accounts::repository::get_account`: the owner always sees their
/// account, and every member sees household-visible accounts. Anything else is
/// reported as 404.
pub async fn load_account_for_viewer(
    pool: &PgPool,
    account_id: Uuid,
    household_id: Uuid,
    viewer_user_id: Uuid,
) -> Result<AccountScope, ApiError> {
    sqlx::query_as::<_, AccountScope>(
        r#"
        SELECT owner_user_id, visibility, is_archived
        FROM accounts
        WHERE id = $1
          AND household_id = $2
          AND (owner_user_id = $3 OR visibility = 'household')
        "#,
    )
    .bind(account_id)
    .bind(household_id)
    .bind(viewer_user_id)
    .fetch_optional(pool)
    .await?
    .ok_or_else(ApiError::not_found)
}

/// Apply the goal/recurring-rule account policy.
///
/// Shared rows are visible to the whole household, so they may only reference
/// household-visible accounts. Otherwise a private balance would leak through a
/// shared aggregate. Personal rows follow the owner's own account access.
pub fn ensure_account_link(scope: &AccountScope, shared: bool) -> Result<(), ApiError> {
    if scope.is_archived {
        return Err(ApiError::bad_request(
            "invalid_account",
            "Archived accounts cannot be linked.",
        ));
    }

    if shared && scope.visibility != "household" {
        return Err(ApiError::bad_request(
            "private_account",
            "Shared items can only reference household-visible accounts.",
        ));
    }

    Ok(())
}

/// Whether a linked account id may appear in a list payload for `viewer`.
///
/// Returns `false` for foreign private accounts so callers can redact the UUID
/// even when a legacy shared row still stores it.
pub fn account_id_visible_to_viewer(scope: &AccountScope, viewer_user_id: Uuid) -> bool {
    scope.owner_user_id == viewer_user_id || scope.visibility == "household"
}

#[cfg(test)]
mod tests {
    use super::{AccountScope, account_id_visible_to_viewer, ensure_account_link};
    use uuid::Uuid;

    fn scope(owner: Uuid, visibility: &str, is_archived: bool) -> AccountScope {
        AccountScope {
            owner_user_id: owner,
            visibility: visibility.to_owned(),
            is_archived,
        }
    }

    #[test]
    fn shared_items_reject_private_accounts() {
        let owner = Uuid::nil();
        assert!(ensure_account_link(&scope(owner, "private", false), true).is_err());
        assert!(ensure_account_link(&scope(owner, "household", false), true).is_ok());
    }

    #[test]
    fn personal_items_accept_any_visible_account() {
        let owner = Uuid::nil();
        assert!(ensure_account_link(&scope(owner, "private", false), false).is_ok());
        assert!(ensure_account_link(&scope(owner, "household", false), false).is_ok());
    }

    #[test]
    fn archived_accounts_are_rejected() {
        let owner = Uuid::nil();
        assert!(ensure_account_link(&scope(owner, "household", true), false).is_err());
        assert!(ensure_account_link(&scope(owner, "household", true), true).is_err());
    }

    #[test]
    fn foreign_private_account_ids_are_not_visible() {
        let owner = Uuid::new_v4();
        let other = Uuid::new_v4();
        assert!(!account_id_visible_to_viewer(
            &scope(owner, "private", false),
            other
        ));
        assert!(account_id_visible_to_viewer(
            &scope(owner, "private", false),
            owner
        ));
        assert!(account_id_visible_to_viewer(
            &scope(owner, "household", false),
            other
        ));
    }
}
