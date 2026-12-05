//! Request-scoped Postgres GUC for household RLS policies (migration 0009).
//!
//! Call `set_local` inside an open transaction before household-scoped queries
//! when you want the database to enforce isolation even if application filters
//! are wrong. When the GUC is unset, policies allow all rows (compat path).
//!
//! Note: PostgreSQL superusers (and `BYPASSRLS` roles) ignore RLS even with
//! `FORCE ROW LEVEL SECURITY`. Production should connect as a non-superuser.

use sqlx::{Postgres, Transaction};
use uuid::Uuid;

use crate::error::ApiError;

pub async fn set_local(
    tx: &mut Transaction<'_, Postgres>,
    household_id: Uuid,
) -> Result<(), ApiError> {
    sqlx::query("SELECT set_config('app.household_id', $1, true)")
        .bind(household_id.to_string())
        .execute(&mut **tx)
        .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use sqlx::PgPool;

    #[sqlx::test(migrations = "./migrations")]
    async fn rls_guc_filters_foreign_household_rows(pool: PgPool) {
        // Superusers bypass FORCE RLS. Probe with a non-superuser role.
        sqlx::query(
            r#"
            DO $$
            BEGIN
              IF NOT EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'expenser_rls_probe') THEN
                CREATE ROLE expenser_rls_probe NOINHERIT;
              END IF;
            END $$;
            "#,
        )
        .execute(&pool)
        .await
        .expect("create probe role");
        sqlx::query("GRANT SELECT ON accounts TO expenser_rls_probe")
            .execute(&pool)
            .await
            .expect("grant select");

        let mut tx = pool.begin().await.expect("begin");

        let household_a: Uuid = sqlx::query_scalar(
            r#"
            INSERT INTO households (name, base_currency, country_code)
            VALUES ('A', 'ILS', 'IL')
            RETURNING id
            "#,
        )
        .fetch_one(&mut *tx)
        .await
        .expect("household a");

        let household_b: Uuid = sqlx::query_scalar(
            r#"
            INSERT INTO households (name, base_currency, country_code)
            VALUES ('B', 'ILS', 'IL')
            RETURNING id
            "#,
        )
        .fetch_one(&mut *tx)
        .await
        .expect("household b");

        let user_a: Uuid = sqlx::query_scalar(
            r#"
            INSERT INTO users (email, password_hash, display_name, locale, timezone, currency)
            VALUES ('a@example.com', 'x', 'A', 'he-IL', 'Asia/Jerusalem', 'ILS')
            RETURNING id
            "#,
        )
        .fetch_one(&mut *tx)
        .await
        .expect("user a");

        let user_b: Uuid = sqlx::query_scalar(
            r#"
            INSERT INTO users (email, password_hash, display_name, locale, timezone, currency)
            VALUES ('b@example.com', 'x', 'B', 'he-IL', 'Asia/Jerusalem', 'ILS')
            RETURNING id
            "#,
        )
        .fetch_one(&mut *tx)
        .await
        .expect("user b");

        sqlx::query(
            r#"
            INSERT INTO household_members (household_id, user_id, role)
            VALUES ($1, $2, 'owner'), ($3, $4, 'owner')
            "#,
        )
        .bind(household_a)
        .bind(user_a)
        .bind(household_b)
        .bind(user_b)
        .execute(&mut *tx)
        .await
        .expect("memberships");

        sqlx::query(
            r#"
            INSERT INTO accounts (household_id, owner_user_id, name, type, currency, visibility)
            VALUES
              ($1, $2, 'Cash A', 'cash', 'ILS', 'household'),
              ($3, $4, 'Cash B', 'cash', 'ILS', 'household')
            "#,
        )
        .bind(household_a)
        .bind(user_a)
        .bind(household_b)
        .bind(user_b)
        .execute(&mut *tx)
        .await
        .expect("accounts");

        set_local(&mut tx, household_a).await.expect("set guc");
        sqlx::query("SET LOCAL ROLE expenser_rls_probe")
            .execute(&mut *tx)
            .await
            .expect("set role");

        let visible: Vec<(String,)> = sqlx::query_as("SELECT name FROM accounts ORDER BY name")
            .fetch_all(&mut *tx)
            .await
            .expect("select");

        assert_eq!(visible.len(), 1, "RLS should hide household B rows");
        assert_eq!(visible[0].0, "Cash A");
    }
}
