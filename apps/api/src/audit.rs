use serde_json::{Value, json};
use sqlx::{Postgres, Transaction};
use uuid::Uuid;

/// Security-relevant audit event. Metadata must never contain passwords,
/// tokens, hashes, or other secrets.
pub struct AuditEntry<'a> {
    pub user_id: Option<Uuid>,
    pub household_id: Option<Uuid>,
    pub action: &'a str,
    pub entity: Option<&'a str>,
    pub entity_id: Option<Uuid>,
    pub metadata: Value,
}

impl<'a> AuditEntry<'a> {
    pub fn new(action: &'a str) -> Self {
        Self {
            user_id: None,
            household_id: None,
            action,
            entity: None,
            entity_id: None,
            metadata: json!({}),
        }
    }

    pub fn user(mut self, user_id: Uuid) -> Self {
        self.user_id = Some(user_id);
        self
    }

    pub fn household(mut self, household_id: Uuid) -> Self {
        self.household_id = Some(household_id);
        self
    }

    pub fn entity(mut self, entity: &'a str, entity_id: Uuid) -> Self {
        self.entity = Some(entity);
        self.entity_id = Some(entity_id);
        self
    }

    pub fn metadata(mut self, metadata: Value) -> Self {
        self.metadata = metadata;
        self
    }
}

/// Record an audit event inside an existing transaction so a security action
/// and its audit trail commit atomically.
pub async fn record_in_tx(
    transaction: &mut Transaction<'_, Postgres>,
    entry: AuditEntry<'_>,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        r#"
        INSERT INTO audit_log (user_id, household_id, action, entity, entity_id, metadata)
        VALUES ($1, $2, $3, $4, $5, $6)
        "#,
    )
    .bind(entry.user_id)
    .bind(entry.household_id)
    .bind(entry.action)
    .bind(entry.entity)
    .bind(entry.entity_id)
    .bind(entry.metadata)
    .execute(&mut **transaction)
    .await?;

    Ok(())
}

/// Best-effort audit write for paths where the primary action must still be
/// reported (for example a login failure). Errors are logged, not surfaced.
pub async fn record_best_effort(pool: &sqlx::PgPool, entry: AuditEntry<'_>) {
    let result = sqlx::query(
        r#"
        INSERT INTO audit_log (user_id, household_id, action, entity, entity_id, metadata)
        VALUES ($1, $2, $3, $4, $5, $6)
        "#,
    )
    .bind(entry.user_id)
    .bind(entry.household_id)
    .bind(entry.action)
    .bind(entry.entity)
    .bind(entry.entity_id)
    .bind(entry.metadata)
    .execute(pool)
    .await;

    if let Err(error) = result {
        tracing::error!(error = %error, "failed to write audit log entry");
    }
}
