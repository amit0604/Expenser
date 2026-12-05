use chrono::{DateTime, Utc};
use sqlx::{PgPool, Postgres, Transaction};
use uuid::Uuid;

#[derive(Debug, sqlx::FromRow)]
pub struct MemberRow {
    pub id: Uuid,
    pub display_name: String,
    pub email: String,
    pub role: String,
    pub joined_at: DateTime<Utc>,
}

pub async fn list_members(
    pool: &PgPool,
    household_id: Uuid,
) -> Result<Vec<MemberRow>, sqlx::Error> {
    sqlx::query_as::<_, MemberRow>(
        r#"
        SELECT u.id, u.display_name, u.email, m.role, m.joined_at
        FROM household_members m
        JOIN users u ON u.id = m.user_id
        WHERE m.household_id = $1
        ORDER BY m.joined_at ASC, u.display_name ASC
        "#,
    )
    .bind(household_id)
    .fetch_all(pool)
    .await
}

/// `None` leaves the existing value untouched.
pub async fn update_user(
    transaction: &mut Transaction<'_, Postgres>,
    user_id: Uuid,
    display_name: Option<String>,
    locale: Option<String>,
    timezone: Option<String>,
    currency: Option<String>,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        r#"
        UPDATE users
        SET display_name = COALESCE($2, display_name),
            locale = COALESCE($3, locale),
            timezone = COALESCE($4, timezone),
            currency = COALESCE($5, currency),
            updated_at = now()
        WHERE id = $1
        "#,
    )
    .bind(user_id)
    .bind(display_name)
    .bind(locale)
    .bind(timezone)
    .bind(currency)
    .execute(&mut **transaction)
    .await?;

    Ok(())
}

/// `None` leaves the existing value untouched.
pub async fn update_household(
    transaction: &mut Transaction<'_, Postgres>,
    household_id: Uuid,
    name: Option<String>,
    base_currency: Option<String>,
    country_code: Option<String>,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        r#"
        UPDATE households
        SET name = COALESCE($2, name),
            base_currency = COALESCE($3, base_currency),
            country_code = COALESCE($4, country_code),
            updated_at = now()
        WHERE id = $1
        "#,
    )
    .bind(household_id)
    .bind(name)
    .bind(base_currency)
    .bind(country_code)
    .execute(&mut **transaction)
    .await?;

    Ok(())
}
