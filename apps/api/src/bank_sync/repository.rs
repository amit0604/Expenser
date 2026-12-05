//! Repository layer for bank_connections and sync_jobs.

use chrono::{DateTime, Utc};
use serde::Serialize;
use sqlx::PgPool;
use uuid::Uuid;

// ---------------------------------------------------------------------------
// Row types (from DB)
// ---------------------------------------------------------------------------

#[derive(Debug, sqlx::FromRow)]
pub struct BankConnectionRow {
    pub id: Uuid,
    pub household_id: Uuid,
    pub owner_user_id: Uuid,
    pub provider: String,
    pub external_ref: String,
    pub token_enc: String,
    pub status: String,
    pub consent_expires_at: Option<DateTime<Utc>>,
    pub last_synced_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, sqlx::FromRow)]
pub struct SyncJobRow {
    pub id: Uuid,
    pub connection_id: Uuid,
    pub household_id: Uuid,
    pub status: String,
    pub triggered_by: Option<Uuid>,
    pub fetched_count: i32,
    pub imported_count: i32,
    pub skipped_count: i32,
    pub error_message: Option<String>,
    pub started_at: DateTime<Utc>,
    pub finished_at: Option<DateTime<Utc>>,
}

// ---------------------------------------------------------------------------
// Serialisable views
// ---------------------------------------------------------------------------

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BankConnectionView {
    pub id: Uuid,
    pub provider: String,
    pub external_ref: String,
    pub status: String,
    pub consent_expires_at: Option<String>,
    pub last_synced_at: Option<String>,
    pub created_at: String,
}

impl From<BankConnectionRow> for BankConnectionView {
    fn from(r: BankConnectionRow) -> Self {
        Self {
            id: r.id,
            provider: r.provider,
            external_ref: r.external_ref,
            status: r.status,
            consent_expires_at: r.consent_expires_at.map(|d| d.to_rfc3339()),
            last_synced_at: r.last_synced_at.map(|d| d.to_rfc3339()),
            created_at: r.created_at.to_rfc3339(),
        }
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncJobView {
    pub id: Uuid,
    pub connection_id: Uuid,
    pub status: String,
    pub fetched_count: i32,
    pub imported_count: i32,
    pub skipped_count: i32,
    pub error_message: Option<String>,
    pub started_at: String,
    pub finished_at: Option<String>,
}

impl From<SyncJobRow> for SyncJobView {
    fn from(r: SyncJobRow) -> Self {
        Self {
            id: r.id,
            connection_id: r.connection_id,
            status: r.status,
            fetched_count: r.fetched_count,
            imported_count: r.imported_count,
            skipped_count: r.skipped_count,
            error_message: r.error_message,
            started_at: r.started_at.to_rfc3339(),
            finished_at: r.finished_at.map(|d| d.to_rfc3339()),
        }
    }
}

// ---------------------------------------------------------------------------
// Queries
// ---------------------------------------------------------------------------

pub async fn list_connections(
    db: &PgPool,
    household_id: Uuid,
    owner_user_id: Uuid,
) -> Result<Vec<BankConnectionRow>, sqlx::Error> {
    sqlx::query_as::<_, BankConnectionRow>(
        r#"
        SELECT id, household_id, owner_user_id, provider, external_ref, token_enc,
               status, consent_expires_at, last_synced_at, created_at, updated_at
        FROM bank_connections
        WHERE household_id = $1
          AND owner_user_id = $2
          AND status != 'revoked'
        ORDER BY created_at DESC
        "#,
    )
    .bind(household_id)
    .bind(owner_user_id)
    .fetch_all(db)
    .await
}

pub async fn get_connection(
    db: &PgPool,
    id: Uuid,
    household_id: Uuid,
    owner_user_id: Uuid,
) -> Result<Option<BankConnectionRow>, sqlx::Error> {
    sqlx::query_as::<_, BankConnectionRow>(
        r#"
        SELECT id, household_id, owner_user_id, provider, external_ref, token_enc,
               status, consent_expires_at, last_synced_at, created_at, updated_at
        FROM bank_connections
        WHERE id = $1 AND household_id = $2 AND owner_user_id = $3
        "#,
    )
    .bind(id)
    .bind(household_id)
    .bind(owner_user_id)
    .fetch_optional(db)
    .await
}

pub struct CreateConnection {
    pub household_id: Uuid,
    pub owner_user_id: Uuid,
    pub provider: String,
    pub external_ref: String,
    pub token_enc: String,
    pub consent_expires_at: Option<DateTime<Utc>>,
}

pub async fn create_connection(
    db: &PgPool,
    c: CreateConnection,
) -> Result<BankConnectionRow, sqlx::Error> {
    sqlx::query_as::<_, BankConnectionRow>(
        r#"
        INSERT INTO bank_connections
            (household_id, owner_user_id, provider, external_ref, token_enc,
             status, consent_expires_at)
        VALUES ($1, $2, $3, $4, $5, 'active', $6)
        RETURNING id, household_id, owner_user_id, provider, external_ref, token_enc,
                  status, consent_expires_at, last_synced_at, created_at, updated_at
        "#,
    )
    .bind(c.household_id)
    .bind(c.owner_user_id)
    .bind(&c.provider)
    .bind(&c.external_ref)
    .bind(&c.token_enc)
    .bind(c.consent_expires_at)
    .fetch_one(db)
    .await
}

/// Revoke a connection (soft-delete).
pub async fn revoke_connection(
    db: &PgPool,
    id: Uuid,
    household_id: Uuid,
    owner_user_id: Uuid,
) -> Result<bool, sqlx::Error> {
    let rows = sqlx::query(
        r#"
        UPDATE bank_connections
        SET status = 'revoked', updated_at = now()
        WHERE id = $1 AND household_id = $2 AND owner_user_id = $3
          AND status != 'revoked'
        "#,
    )
    .bind(id)
    .bind(household_id)
    .bind(owner_user_id)
    .execute(db)
    .await?
    .rows_affected();
    Ok(rows > 0)
}

/// Mark last_synced_at and optionally update status.
pub async fn update_after_sync(db: &PgPool, id: Uuid, status: &str) -> Result<(), sqlx::Error> {
    sqlx::query(
        r#"
        UPDATE bank_connections
        SET last_synced_at = now(), status = $2, updated_at = now()
        WHERE id = $1
        "#,
    )
    .bind(id)
    .bind(status)
    .execute(db)
    .await?;
    Ok(())
}

// ---------------------------------------------------------------------------
// Sync jobs
// ---------------------------------------------------------------------------

pub async fn create_sync_job(
    db: &PgPool,
    connection_id: Uuid,
    household_id: Uuid,
    triggered_by: Option<Uuid>,
) -> Result<SyncJobRow, sqlx::Error> {
    sqlx::query_as::<_, SyncJobRow>(
        r#"
        INSERT INTO sync_jobs (connection_id, household_id, triggered_by)
        VALUES ($1, $2, $3)
        RETURNING id, connection_id, household_id, status, triggered_by,
                  fetched_count, imported_count, skipped_count, error_message,
                  started_at, finished_at
        "#,
    )
    .bind(connection_id)
    .bind(household_id)
    .bind(triggered_by)
    .fetch_one(db)
    .await
}

pub struct FinishJob {
    pub status: String,
    pub fetched_count: i32,
    pub imported_count: i32,
    pub skipped_count: i32,
    pub error_message: Option<String>,
}

pub async fn finish_sync_job(db: &PgPool, job_id: Uuid, f: FinishJob) -> Result<(), sqlx::Error> {
    sqlx::query(
        r#"
        UPDATE sync_jobs
        SET status = $2, fetched_count = $3, imported_count = $4,
            skipped_count = $5, error_message = $6, finished_at = now()
        WHERE id = $1
        "#,
    )
    .bind(job_id)
    .bind(&f.status)
    .bind(f.fetched_count)
    .bind(f.imported_count)
    .bind(f.skipped_count)
    .bind(f.error_message.as_deref())
    .execute(db)
    .await?;
    Ok(())
}

pub async fn list_sync_jobs(
    db: &PgPool,
    connection_id: Uuid,
    household_id: Uuid,
) -> Result<Vec<SyncJobRow>, sqlx::Error> {
    sqlx::query_as::<_, SyncJobRow>(
        r#"
        SELECT id, connection_id, household_id, status, triggered_by,
               fetched_count, imported_count, skipped_count, error_message,
               started_at, finished_at
        FROM sync_jobs
        WHERE connection_id = $1 AND household_id = $2
        ORDER BY started_at DESC
        LIMIT 20
        "#,
    )
    .bind(connection_id)
    .bind(household_id)
    .fetch_all(db)
    .await
}
