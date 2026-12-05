pub mod client;
pub mod csrf;
pub mod email_tokens;
pub mod extractor;
pub mod origin;
pub mod password;
pub mod public;
pub mod routes;
pub mod session;

use serde::Serialize;
use sqlx::PgPool;
use uuid::Uuid;

pub use client::ClientInfo;
pub use extractor::{CsrfVerified, CurrentUser};

#[derive(Debug, Clone, Serialize, sqlx::FromRow)]
#[serde(rename_all = "camelCase")]
pub struct UserRecord {
    pub id: Uuid,
    pub email: String,
    pub display_name: String,
    pub locale: String,
    pub timezone: String,
    pub currency: String,
}

#[derive(Debug, Clone, Serialize, sqlx::FromRow)]
#[serde(rename_all = "camelCase")]
pub struct HouseholdRecord {
    pub id: Uuid,
    pub name: String,
    pub base_currency: String,
    pub country_code: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    Owner,
    Admin,
    Member,
}

impl Role {
    pub fn from_db(value: &str) -> Option<Self> {
        match value {
            "owner" => Some(Self::Owner),
            "admin" => Some(Self::Admin),
            "member" => Some(Self::Member),
            _ => None,
        }
    }

    pub fn can_manage_household(self) -> bool {
        matches!(self, Self::Owner | Self::Admin)
    }

    /// Shared (non-personal) budgets, goals, and recurring rules.
    pub fn can_manage_steering(self) -> bool {
        matches!(self, Self::Owner | Self::Admin)
    }

    /// Household import profiles and commits that affect shared ledger state.
    pub fn can_manage_imports(self) -> bool {
        matches!(self, Self::Owner | Self::Admin)
    }
}

#[cfg(test)]
mod role_tests {
    use super::Role;

    #[test]
    fn members_cannot_manage_shared_steering_or_imports() {
        assert!(!Role::Member.can_manage_steering());
        assert!(!Role::Member.can_manage_imports());
        assert!(!Role::Member.can_manage_household());
        assert!(Role::Admin.can_manage_steering());
        assert!(Role::Owner.can_manage_imports());
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AuthPayload {
    pub user: UserRecord,
    pub household: HouseholdRecord,
    pub role: Role,
}

#[derive(sqlx::FromRow)]
pub struct MembershipRow {
    pub id: Uuid,
    pub name: String,
    pub base_currency: String,
    pub country_code: Option<String>,
    pub role: String,
}

impl MembershipRow {
    pub fn into_parts(self) -> Option<(HouseholdRecord, Role)> {
        let role = Role::from_db(&self.role)?;
        Some((
            HouseholdRecord {
                id: self.id,
                name: self.name,
                base_currency: self.base_currency,
                country_code: self.country_code,
            },
            role,
        ))
    }
}

pub async fn fetch_membership(
    pool: &PgPool,
    user_id: Uuid,
) -> Result<Option<MembershipRow>, sqlx::Error> {
    sqlx::query_as::<_, MembershipRow>(
        r#"
        SELECT h.id, h.name, h.base_currency, h.country_code, m.role
        FROM household_members m
        JOIN households h ON h.id = m.household_id
        WHERE m.user_id = $1
        ORDER BY m.joined_at ASC
        LIMIT 1
        "#,
    )
    .bind(user_id)
    .fetch_optional(pool)
    .await
}

pub async fn load_auth_payload(
    pool: &PgPool,
    user_id: Uuid,
) -> Result<Option<AuthPayload>, sqlx::Error> {
    let user = sqlx::query_as::<_, UserRecord>(
        r#"
        SELECT id, email, display_name, locale, timezone, currency
        FROM users
        WHERE id = $1
        "#,
    )
    .bind(user_id)
    .fetch_optional(pool)
    .await?;

    let Some(user) = user else {
        return Ok(None);
    };

    let Some(membership) = fetch_membership(pool, user_id).await? else {
        return Ok(None);
    };
    let Some((household, role)) = membership.into_parts() else {
        tracing::error!(%user_id, "household membership has an invalid role");
        return Ok(None);
    };

    Ok(Some(AuthPayload {
        user,
        household,
        role,
    }))
}
