use axum::{
    Json,
    extract::{Multipart, Path, State},
    http::StatusCode,
    response::IntoResponse,
};
use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use uuid::Uuid;

use crate::{
    AppState,
    audit::{self, AuditEntry},
    auth::CurrentUser,
    error::ApiError,
    validation::JsonBody,
};

use super::{
    parser::{self, ColumnMap},
    repository,
};

// ---------------------------------------------------------------------------
// View types
// ---------------------------------------------------------------------------

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProfileView {
    pub id: Uuid,
    pub household_id: Uuid,
    pub name: String,
    pub delimiter: String,
    pub date_format: String,
    pub decimal_separator: String,
    pub column_map: Value,
    pub created_at: String,
    pub updated_at: String,
}

impl From<repository::ImportProfileRow> for ProfileView {
    fn from(r: repository::ImportProfileRow) -> Self {
        Self {
            id: r.id,
            household_id: r.household_id,
            name: r.name,
            delimiter: r.delimiter,
            date_format: r.date_format,
            decimal_separator: r.decimal_separator,
            column_map: r.column_map,
            created_at: r.created_at.to_rfc3339(),
            updated_at: r.updated_at.to_rfc3339(),
        }
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BatchView {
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
    pub created_at: String,
}

impl From<repository::ImportBatchRow> for BatchView {
    fn from(r: repository::ImportBatchRow) -> Self {
        Self {
            id: r.id,
            household_id: r.household_id,
            account_id: r.account_id,
            source: r.source,
            filename: r.filename,
            profile_id: r.profile_id,
            status: r.status,
            row_count: r.row_count,
            imported_count: r.imported_count,
            skipped_count: r.skipped_count,
            error_message: r.error_message,
            created_at: r.created_at.to_rfc3339(),
        }
    }
}

/// A single preview row returned to the client.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PreviewRow {
    pub row: usize,
    pub date: Option<String>,
    pub amount_minor: Option<i64>,
    pub payee: Option<String>,
    pub notes: Option<String>,
    pub skipped: bool,
    pub skip_reason: Option<String>,
    pub is_duplicate: bool,
    pub dedupe_hash: Option<String>,
    /// Category suggested by rules, if any.
    pub suggested_category_id: Option<Uuid>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PreviewResponse {
    pub batch_id: Uuid,
    pub headers: Option<Vec<String>>,
    pub rows: Vec<PreviewRow>,
    pub total: usize,
    pub skipped: usize,
    pub duplicates: usize,
    pub importable: usize,
}

// ---------------------------------------------------------------------------
// Request bodies
// ---------------------------------------------------------------------------

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProfileRequest {
    pub name: String,
    pub delimiter: String,
    pub date_format: String,
    pub decimal_separator: String,
    pub column_map: Value,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CommitRequest {
    pub batch_id: Uuid,
    pub account_id: Uuid,
    /// Only commit these row indices (0-based within the preview list).
    /// If None, commit all importable rows.
    pub row_indices: Option<Vec<usize>>,
}

// ---------------------------------------------------------------------------
// Profile CRUD handlers
// ---------------------------------------------------------------------------

pub async fn list_profiles(
    State(state): State<AppState>,
    current: CurrentUser,
) -> Result<Json<Vec<ProfileView>>, ApiError> {
    let rows = repository::list_profiles(&state.db, current.household.id).await?;
    Ok(Json(rows.into_iter().map(ProfileView::from).collect()))
}

pub async fn get_profile(
    State(state): State<AppState>,
    current: CurrentUser,
    Path(profile_id): Path<Uuid>,
) -> Result<Json<ProfileView>, ApiError> {
    let row = repository::get_profile(&state.db, profile_id, current.household.id)
        .await?
        .ok_or_else(ApiError::not_found)?;
    Ok(Json(ProfileView::from(row)))
}

pub async fn create_profile(
    State(state): State<AppState>,
    current: CurrentUser,
    JsonBody(payload): JsonBody<ProfileRequest>,
) -> Result<impl IntoResponse, ApiError> {
    if !current.role.can_manage_imports() {
        return Err(ApiError::forbidden());
    }
    validate_profile_request(&payload)?;
    let mut tx = state.db.begin().await?;
    let row = repository::create_profile(
        &mut tx,
        repository::UpsertProfile {
            household_id: current.household.id,
            name: payload.name.trim().to_owned(),
            delimiter: payload.delimiter,
            date_format: payload.date_format,
            decimal_separator: payload.decimal_separator,
            column_map: payload.column_map,
        },
    )
    .await?;
    audit::record_in_tx(
        &mut tx,
        AuditEntry::new("import_profile_created")
            .user(current.user.id)
            .household(current.household.id)
            .entity("import_profile", row.id),
    )
    .await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(ProfileView::from(row))))
}

pub async fn update_profile(
    State(state): State<AppState>,
    current: CurrentUser,
    Path(profile_id): Path<Uuid>,
    JsonBody(payload): JsonBody<ProfileRequest>,
) -> Result<Json<ProfileView>, ApiError> {
    if !current.role.can_manage_imports() {
        return Err(ApiError::forbidden());
    }
    validate_profile_request(&payload)?;
    let mut tx = state.db.begin().await?;
    let row = repository::update_profile(
        &mut tx,
        profile_id,
        current.household.id,
        repository::UpsertProfile {
            household_id: current.household.id,
            name: payload.name.trim().to_owned(),
            delimiter: payload.delimiter,
            date_format: payload.date_format,
            decimal_separator: payload.decimal_separator,
            column_map: payload.column_map,
        },
    )
    .await?
    .ok_or_else(ApiError::not_found)?;
    audit::record_in_tx(
        &mut tx,
        AuditEntry::new("import_profile_updated")
            .user(current.user.id)
            .household(current.household.id)
            .entity("import_profile", row.id),
    )
    .await?;
    tx.commit().await?;
    Ok(Json(ProfileView::from(row)))
}

pub async fn delete_profile(
    State(state): State<AppState>,
    current: CurrentUser,
    Path(profile_id): Path<Uuid>,
) -> Result<StatusCode, ApiError> {
    if !current.role.can_manage_imports() {
        return Err(ApiError::forbidden());
    }
    let mut tx = state.db.begin().await?;
    let found = repository::delete_profile(&mut tx, profile_id, current.household.id).await?;
    if !found {
        return Err(ApiError::not_found());
    }
    audit::record_in_tx(
        &mut tx,
        AuditEntry::new("import_profile_deleted")
            .user(current.user.id)
            .household(current.household.id)
            .entity("import_profile", profile_id),
    )
    .await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

fn validate_profile_request(p: &ProfileRequest) -> Result<(), ApiError> {
    if p.name.trim().is_empty() || p.name.len() > 80 {
        return Err(ApiError::bad_request(
            "invalid_name",
            "Name must be 1–80 characters.",
        ));
    }
    if !matches!(p.delimiter.as_str(), "," | ";" | "\t") {
        return Err(ApiError::bad_request(
            "invalid_delimiter",
            "Delimiter must be comma, semicolon, or tab.",
        ));
    }
    if !matches!(p.decimal_separator.as_str(), "." | ",") {
        return Err(ApiError::bad_request(
            "invalid_decimal_separator",
            "Decimal separator must be '.' or ','.",
        ));
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Batch list
// ---------------------------------------------------------------------------

pub async fn list_batches(
    State(state): State<AppState>,
    current: CurrentUser,
) -> Result<Json<Vec<BatchView>>, ApiError> {
    let rows = repository::list_batches(&state.db, current.household.id).await?;
    Ok(Json(rows.into_iter().map(BatchView::from).collect()))
}

// ---------------------------------------------------------------------------
// Upload → Preview
// ---------------------------------------------------------------------------

/// `POST /api/imports/preview`
/// Accepts `multipart/form-data` with:
///   - `file`       : the CSV/TSV bytes
///   - `account_id` : UUID of the target account
///   - `profile_id` : (optional) UUID of a saved import profile
///   - `delimiter`  : (optional) override delimiter char
///   - `date_format`: (optional) override date format
///   - `decimal_separator`: (optional) '.' or ','
///   - `has_header` : "true"/"false" (default "true")
///   - `column_map` : JSON string of column mapping
pub async fn preview(
    State(state): State<AppState>,
    current: CurrentUser,
    mut multipart: Multipart,
) -> Result<Json<PreviewResponse>, ApiError> {
    if !current.role.can_manage_imports() {
        return Err(ApiError::forbidden());
    }
    // --- Collect multipart fields ---
    let mut file_bytes: Option<Vec<u8>> = None;
    let mut filename: Option<String> = None;
    let mut account_id_str: Option<String> = None;
    let mut profile_id_str: Option<String> = None;
    let mut delimiter_str: Option<String> = None;
    let mut date_format: Option<String> = None;
    let mut decimal_separator: Option<String> = None;
    let mut has_header_str: Option<String> = None;
    let mut column_map_str: Option<String> = None;

    while let Some(field) = multipart.next_field().await.map_err(|_| {
        tracing::debug!("multipart parse failed");
        ApiError::bad_request("multipart_error", "The upload could not be parsed.")
    })? {
        let name = field.name().unwrap_or("").to_owned();
        match name.as_str() {
            "file" => {
                filename = field.file_name().map(|s| s.to_owned());
                let bytes = field.bytes().await.map_err(|_| {
                    tracing::debug!("multipart field read failed");
                    ApiError::bad_request("file_read_error", "The uploaded file could not be read.")
                })?;
                if bytes.len() > 10 * 1024 * 1024 {
                    return Err(ApiError::bad_request(
                        "file_too_large",
                        "File must be ≤10 MB.",
                    ));
                }
                file_bytes = Some(bytes.to_vec());
            }
            "account_id" => account_id_str = Some(field.text().await.unwrap_or_default()),
            "profile_id" => profile_id_str = Some(field.text().await.unwrap_or_default()),
            "delimiter" => delimiter_str = Some(field.text().await.unwrap_or_default()),
            "date_format" => date_format = Some(field.text().await.unwrap_or_default()),
            "decimal_separator" => decimal_separator = Some(field.text().await.unwrap_or_default()),
            "has_header" => has_header_str = Some(field.text().await.unwrap_or_default()),
            "column_map" => column_map_str = Some(field.text().await.unwrap_or_default()),
            _ => {}
        }
    }

    let bytes = file_bytes
        .ok_or_else(|| ApiError::bad_request("missing_file", "Upload a CSV or TSV file."))?;

    let account_id: Uuid = account_id_str
        .as_deref()
        .and_then(|s| s.parse().ok())
        .ok_or_else(|| ApiError::bad_request("missing_account_id", "Provide account_id."))?;

    // Verify account access.
    let account = crate::accounts::repository::get_account(
        &state.db,
        account_id,
        current.household.id,
        current.user.id,
    )
    .await?
    .ok_or_else(ApiError::not_found)?;

    // Load profile if provided.
    let profile = if let Some(pid_str) = &profile_id_str {
        if let Ok(pid) = pid_str.parse::<Uuid>() {
            repository::get_profile(&state.db, pid, current.household.id).await?
        } else {
            None
        }
    } else {
        None
    };

    // Resolve parse settings: explicit field > profile > defaults.
    let delimiter_byte = delimiter_str
        .as_deref()
        .or_else(|| profile.as_ref().map(|p| p.delimiter.as_str()))
        .map(|s| match s {
            "\t" | "tab" => b'\t',
            ";" => b';',
            _ => b',',
        })
        .unwrap_or_else(|| parser::detect_delimiter(&bytes));

    let date_fmt = date_format
        .as_deref()
        .or_else(|| profile.as_ref().map(|p| p.date_format.as_str()))
        .unwrap_or("%Y-%m-%d")
        .to_owned();

    let dec_sep_char = decimal_separator
        .as_deref()
        .or_else(|| profile.as_ref().map(|p| p.decimal_separator.as_str()))
        .and_then(|s| s.chars().next())
        .unwrap_or('.');

    let has_header = has_header_str
        .as_deref()
        .map(|s| s != "false")
        .unwrap_or(true);

    let col_map: ColumnMap = if let Some(ref cm_str) = column_map_str {
        serde_json::from_str::<Value>(cm_str)
            .map(|v| ColumnMap::from_json(&v))
            .unwrap_or_default()
    } else if let Some(ref p) = profile {
        ColumnMap::from_json(&p.column_map)
    } else {
        ColumnMap::default()
    };

    // Run the parser in a blocking thread.
    let bytes_clone = bytes.clone();
    let date_fmt_clone = date_fmt.clone();
    let col_map_clone = col_map.clone();
    let parse_result = tokio::task::spawn_blocking(move || {
        parser::parse_csv(
            &bytes_clone,
            delimiter_byte,
            has_header,
            &col_map_clone,
            &date_fmt_clone,
            dec_sep_char,
        )
    })
    .await
    .map_err(|e| {
        tracing::error!(%e, "parser task panicked");
        ApiError::internal()
    })?;

    // Load categorization rules.
    let rules = repository::list_rules(&state.db, current.household.id).await?;

    // Compute occurrence indices for deduplication.
    let occurrences = parser::assign_occurrence_indices(&parse_result.rows);

    // Check which dedupe hashes already exist in the DB.
    let hashes_to_check: Vec<String> = parse_result
        .rows
        .iter()
        .enumerate()
        .filter(|(_, r)| !r.skipped && r.date.is_some() && r.amount_minor.is_some())
        .map(|(i, r)| {
            let occ = occurrences.get(&i).copied().unwrap_or(0);
            parser::dedupe_hash(
                account.id,
                r.date.unwrap(),
                r.amount_minor.unwrap(),
                r.payee.as_deref(),
                occ,
            )
        })
        .collect();

    // Bulk existence check.
    let existing_hashes: std::collections::HashSet<String> = if hashes_to_check.is_empty() {
        std::collections::HashSet::new()
    } else {
        sqlx::query_scalar::<_, String>(
            r#"
            SELECT dedupe_hash FROM transactions
            WHERE account_id = $1 AND dedupe_hash = ANY($2)
            "#,
        )
        .bind(account.id)
        .bind(&hashes_to_check)
        .fetch_all(&state.db)
        .await?
        .into_iter()
        .collect()
    };

    // Build preview rows.
    let mut preview_rows = Vec::new();
    let mut dup_count = 0usize;
    let mut skip_count = 0usize;
    let mut importable = 0usize;

    for (i, row) in parse_result.rows.iter().enumerate() {
        let occ = occurrences.get(&i).copied().unwrap_or(0);
        let (is_duplicate, dedupe_hash_str) =
            if let (false, Some(date), Some(amount)) = (row.skipped, row.date, row.amount_minor) {
                let h = parser::dedupe_hash(account.id, date, amount, row.payee.as_deref(), occ);
                let dup = existing_hashes.contains(&h);
                (dup, Some(h))
            } else {
                (false, None)
            };

        let suggested_category_id =
            repository::apply_rules(&rules, row.payee.as_deref(), row.notes.as_deref());

        let effectively_skipped = row.skipped || is_duplicate;
        if row.skipped {
            skip_count += 1;
        }
        if is_duplicate {
            dup_count += 1;
        }
        if !effectively_skipped {
            importable += 1;
        }

        preview_rows.push(PreviewRow {
            row: row.row,
            date: row.date.map(|d| d.to_string()),
            amount_minor: row.amount_minor,
            payee: row.payee.clone(),
            notes: row.notes.clone(),
            skipped: row.skipped,
            skip_reason: row.skip_reason.clone(),
            is_duplicate,
            dedupe_hash: dedupe_hash_str,
            suggested_category_id,
        });
    }

    // Create a pending batch record.
    let mut tx = state.db.begin().await?;
    let profile_id = profile.as_ref().map(|p| p.id);
    let batch = repository::create_batch(
        &mut tx,
        current.household.id,
        account_id,
        filename,
        profile_id,
        Some(current.user.id),
    )
    .await?;
    repository::update_batch_status(
        &mut tx,
        batch.id,
        "previewing",
        preview_rows.len() as i32,
        0,
        skip_count as i32,
        None,
    )
    .await?;
    tx.commit().await?;

    let total = preview_rows.len();
    Ok(Json(PreviewResponse {
        batch_id: batch.id,
        headers: parse_result.headers,
        rows: preview_rows,
        total,
        skipped: skip_count,
        duplicates: dup_count,
        importable,
    }))
}

// ---------------------------------------------------------------------------
// Commit
// ---------------------------------------------------------------------------

/// `POST /api/imports/commit`
/// Takes the batch_id from a previous preview and the parsed rows to commit.
/// Re-runs deduplication and inserts non-duplicate rows atomically.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CommitRowRequest {
    pub date: String,
    pub amount_minor: i64,
    pub currency: String,
    pub payee: Option<String>,
    pub notes: Option<String>,
    pub category_id: Option<Uuid>,
    pub dedupe_hash: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CommitImportRequest {
    pub batch_id: Uuid,
    pub account_id: Uuid,
    pub rows: Vec<CommitRowRequest>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CommitResponse {
    pub batch_id: Uuid,
    pub imported: usize,
    pub skipped_duplicates: usize,
}

pub async fn commit(
    State(state): State<AppState>,
    current: CurrentUser,
    JsonBody(payload): JsonBody<CommitImportRequest>,
) -> Result<Json<CommitResponse>, ApiError> {
    if !current.role.can_manage_imports() {
        return Err(ApiError::forbidden());
    }
    // Verify batch belongs to this household.
    let batch = repository::get_batch(&state.db, payload.batch_id, current.household.id)
        .await?
        .ok_or_else(ApiError::not_found)?;

    if batch.status == "committed" {
        return Err(ApiError::bad_request(
            "already_committed",
            "This batch has already been committed.",
        ));
    }

    // Verify account access.
    let _account = crate::accounts::repository::get_account(
        &state.db,
        payload.account_id,
        current.household.id,
        current.user.id,
    )
    .await?
    .ok_or_else(ApiError::not_found)?;

    // The batch and the commit must target the same account. Otherwise a caller
    // could preview for account A and write rows into account B.
    if batch.account_id != payload.account_id {
        return Err(ApiError::bad_request(
            "batch_account_mismatch",
            "The batch was created for a different account.",
        ));
    }

    // Only the member who created the preview may commit it.
    if let Some(created_by) = batch.created_by
        && created_by != current.user.id
    {
        return Err(ApiError::not_found());
    }

    // Validate every category before opening the write transaction so a foreign
    // UUID is rejected up front instead of surfacing as a constraint error.
    for row in &payload.rows {
        if let Some(category_id) = row.category_id {
            crate::household_scope::ensure_category_in_household(
                &state.db,
                category_id,
                current.household.id,
            )
            .await?;
        }
    }

    // Atomic commit: insert all non-duplicate rows in one transaction.
    let mut tx = state.db.begin().await?;
    let mut imported = 0usize;
    let mut skipped_dups = 0usize;

    for row in &payload.rows {
        let date = row.date.parse::<NaiveDate>().map_err(|_| {
            ApiError::bad_request("invalid_date", format!("Cannot parse date: {}", row.date))
        })?;

        let currency = crate::validation::normalize_currency(&row.currency);
        if crate::validation::validate_currency(&currency).is_err() {
            return Err(ApiError::bad_request(
                "invalid_currency",
                "Currency must be 3 letters.",
            ));
        }

        // Skip duplicates by hash if provided.
        if let Some(ref hash) = row.dedupe_hash {
            let exists: bool = sqlx::query_scalar(
                "SELECT EXISTS(SELECT 1 FROM transactions WHERE account_id = $1 AND dedupe_hash = $2)",
            )
            .bind(payload.account_id)
            .bind(hash)
            .fetch_one(&mut *tx)
            .await?;
            if exists {
                skipped_dups += 1;
                continue;
            }
        }

        sqlx::query(
            r#"
            INSERT INTO transactions (
                household_id, account_id, booked_at, amount_minor, currency,
                category_id, payee, notes, import_batch_id, dedupe_hash, created_by
            ) VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11)
            ON CONFLICT (account_id, dedupe_hash)
            WHERE dedupe_hash IS NOT NULL
            DO NOTHING
            "#,
        )
        .bind(current.household.id)
        .bind(payload.account_id)
        .bind(date)
        .bind(row.amount_minor)
        .bind(&currency)
        .bind(row.category_id)
        .bind(
            row.payee
                .as_deref()
                .map(|s| s.trim())
                .filter(|s| !s.is_empty()),
        )
        .bind(
            row.notes
                .as_deref()
                .map(|s| s.trim())
                .filter(|s| !s.is_empty()),
        )
        .bind(payload.batch_id)
        .bind(row.dedupe_hash.as_deref())
        .bind(current.user.id)
        .execute(&mut *tx)
        .await?;

        imported += 1;
    }

    repository::update_batch_status(
        &mut tx,
        payload.batch_id,
        "committed",
        payload.rows.len() as i32,
        imported as i32,
        skipped_dups as i32,
        None,
    )
    .await?;

    audit::record_in_tx(
        &mut tx,
        AuditEntry::new("import_committed")
            .user(current.user.id)
            .household(current.household.id)
            .entity("import_batch", payload.batch_id),
    )
    .await?;

    tx.commit().await?;

    Ok(Json(CommitResponse {
        batch_id: payload.batch_id,
        imported,
        skipped_duplicates: skipped_dups,
    }))
}
