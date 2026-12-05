//! CSV/TSV parser for the import pipeline.
//!
//! Takes raw bytes + a column map and produces normalized staging rows.
//! All parsing is synchronous and bounded — called inside `spawn_blocking`.

use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// A logical column mapping: logical name → 0-based column index (or None if unmapped).
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ColumnMap {
    /// Column index for the transaction date.
    pub date: Option<usize>,
    /// Combined amount column (positive = credit, negative = debit).
    pub amount: Option<usize>,
    /// Debit-only column (always positive; subtracted from balance).
    pub debit: Option<usize>,
    /// Credit-only column (always positive; added to balance).
    pub credit: Option<usize>,
    /// Payee / merchant name column.
    pub payee: Option<usize>,
    /// Description / memo column.
    pub description: Option<usize>,
    /// User notes column.
    pub notes: Option<usize>,
}

impl ColumnMap {
    /// Build from a JSON object where keys are logical names and values are
    /// column indices (integers).
    pub fn from_json(map: &serde_json::Value) -> Self {
        let get = |key: &str| -> Option<usize> { map.get(key)?.as_u64().map(|n| n as usize) };
        Self {
            date: get("date"),
            amount: get("amount"),
            debit: get("debit"),
            credit: get("credit"),
            payee: get("payee"),
            description: get("description"),
            notes: get("notes"),
        }
    }
}

/// A single parsed staging row (not yet committed to `transactions`).
#[derive(Debug, Clone, Serialize)]
pub struct StagingRow {
    /// 1-based row number in the original file (after header).
    pub row: usize,
    pub date: Option<NaiveDate>,
    pub amount_minor: Option<i64>,
    pub payee: Option<String>,
    pub notes: Option<String>,
    /// Whether this row was skipped (e.g. blank, header, or parse error).
    pub skipped: bool,
    pub skip_reason: Option<String>,
    /// SHA-256 based dedupe hash: (account_id, date, amount, norm_payee).
    /// Computed later (after account_id is known).
    pub raw_date: String,
    pub raw_amount: String,
}

/// Parse result.
#[derive(Debug)]
pub struct ParseResult {
    pub rows: Vec<StagingRow>,
    /// Auto-detected headers (if present).
    pub headers: Option<Vec<String>>,
}

/// Auto-detect the delimiter by scanning the first 2048 bytes.
pub fn detect_delimiter(bytes: &[u8]) -> u8 {
    let sample = &bytes[..bytes.len().min(2048)];
    let text = String::from_utf8_lossy(sample);

    let tab_count = text.chars().filter(|&c| c == '\t').count();
    let semi_count = text.chars().filter(|&c| c == ';').count();
    let comma_count = text.chars().filter(|&c| c == ',').count();

    if tab_count >= semi_count && tab_count >= comma_count {
        b'\t'
    } else if semi_count > comma_count {
        b';'
    } else {
        b','
    }
}

/// Parse `date_str` with the given format string (strftime-style).
/// Falls back to a list of common formats if the provided format fails.
fn parse_date(date_str: &str, format: &str) -> Option<NaiveDate> {
    let s = date_str.trim();
    // Try provided format first.
    if let Ok(d) = NaiveDate::parse_from_str(s, format) {
        return Some(d);
    }
    // Fallbacks.
    for fmt in &[
        "%Y-%m-%d", "%d/%m/%Y", "%m/%d/%Y", "%d-%m-%Y", "%m-%d-%Y", "%d.%m.%Y", "%Y/%m/%d",
    ] {
        if let Ok(d) = NaiveDate::parse_from_str(s, fmt) {
            return Some(d);
        }
    }
    None
}

/// Parse an amount string into minor units (integer cents).
/// Handles both comma and dot decimal separators.
fn parse_amount(raw: &str, decimal_separator: char) -> Option<i64> {
    let s = raw.trim();
    if s.is_empty() {
        return None;
    }
    // Remove currency symbols, spaces, thousands separators.
    let (thousands_sep, dec_sep) = if decimal_separator == ',' {
        ('.', ',')
    } else {
        (',', '.')
    };
    let cleaned: String = s
        .chars()
        .filter(|&c| c == dec_sep || c == '-' || c.is_ascii_digit())
        .collect::<String>()
        .replace(thousands_sep, "")
        .replace(dec_sep, ".");

    cleaned
        .parse::<f64>()
        .ok()
        .map(|f| (f * 100.0).round() as i64)
}

/// Parse CSV/TSV bytes into staging rows.
///
/// `delimiter`: the field separator byte (b',', b';', or b'\t').
/// `has_header`: whether the first row is a header.
/// `column_map`: which column index holds which logical field.
/// `date_format`: strftime format string for the date column.
/// `decimal_separator`: '.' or ','.
pub fn parse_csv(
    bytes: &[u8],
    delimiter: u8,
    has_header: bool,
    column_map: &ColumnMap,
    date_format: &str,
    decimal_separator: char,
) -> ParseResult {
    let mut reader = csv::ReaderBuilder::new()
        .delimiter(delimiter)
        .has_headers(has_header)
        .flexible(true)
        .from_reader(bytes);

    let headers = if has_header {
        reader
            .headers()
            .ok()
            .map(|h| h.iter().map(|s| s.to_owned()).collect::<Vec<_>>())
    } else {
        None
    };

    let mut rows = Vec::new();

    for (row_idx, record) in reader.records().enumerate() {
        let row_num = row_idx + 1;
        let record = match record {
            Ok(r) => r,
            Err(e) => {
                rows.push(StagingRow {
                    row: row_num,
                    date: None,
                    amount_minor: None,
                    payee: None,
                    notes: None,
                    skipped: true,
                    skip_reason: Some(format!("Parse error: {e}")),
                    raw_date: String::new(),
                    raw_amount: String::new(),
                });
                continue;
            }
        };

        let get =
            |idx: Option<usize>| -> &str { idx.and_then(|i| record.get(i)).unwrap_or("").trim() };

        // Date
        let raw_date = get(column_map.date).to_owned();
        let date = column_map
            .date
            .and_then(|_| parse_date(&raw_date, date_format));

        // Amount: prefer combined amount column; fall back to debit/credit split.
        let raw_amount;
        let amount_minor;
        if let Some(_idx) = column_map.amount {
            raw_amount = get(column_map.amount).to_owned();
            amount_minor = parse_amount(&raw_amount, decimal_separator);
        } else {
            let debit_str = get(column_map.debit);
            let credit_str = get(column_map.credit);
            raw_amount = format!("debit={debit_str} credit={credit_str}");
            let debit = parse_amount(debit_str, decimal_separator).unwrap_or(0);
            let credit = parse_amount(credit_str, decimal_separator).unwrap_or(0);
            amount_minor = if debit == 0 && credit == 0 {
                None
            } else {
                Some(credit - debit)
            };
        }

        // Payee: prefer `payee` column, fall back to `description`.
        let payee = {
            let p = get(column_map.payee);
            let d = get(column_map.description);
            let raw = if !p.is_empty() { p } else { d };
            if raw.is_empty() {
                None
            } else {
                Some(raw.to_owned())
            }
        };

        // Notes
        let notes = {
            let n = get(column_map.notes);
            if n.is_empty() {
                None
            } else {
                Some(n.to_owned())
            }
        };

        // Skip completely blank rows.
        if raw_date.is_empty() && raw_amount.is_empty() && payee.is_none() {
            rows.push(StagingRow {
                row: row_num,
                date: None,
                amount_minor: None,
                payee: None,
                notes: None,
                skipped: true,
                skip_reason: Some("Blank row".to_owned()),
                raw_date,
                raw_amount,
            });
            continue;
        }

        let mut skip_reason = None;
        let skipped;
        if date.is_none() && column_map.date.is_some() {
            skip_reason = Some(format!("Cannot parse date: {raw_date:?}"));
            skipped = true;
        } else if amount_minor.is_none() {
            skip_reason = Some(format!("Cannot parse amount: {raw_amount:?}"));
            skipped = true;
        } else {
            skipped = false;
        }

        rows.push(StagingRow {
            row: row_num,
            date,
            amount_minor,
            payee,
            notes,
            skipped,
            skip_reason,
            raw_date,
            raw_amount,
        });
    }

    ParseResult { rows, headers }
}

/// Compute a dedupe hash for a staging row given the account id.
/// Format: SHA-256( account_id || date || amount_minor || normalized_payee )
pub fn dedupe_hash(
    account_id: uuid::Uuid,
    date: NaiveDate,
    amount_minor: i64,
    payee: Option<&str>,
    occurrence: u32,
) -> String {
    use sha2::{Digest, Sha256};
    let normalized_payee = payee
        .unwrap_or("")
        .to_lowercase()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    let input = format!("{account_id}|{date}|{amount_minor}|{normalized_payee}|{occurrence}");
    let hash = Sha256::digest(input.as_bytes());
    // Encode as hex for readability.
    hash.iter().map(|b| format!("{b:02x}")).collect::<String>()
}

/// Detect per-day duplicate occurrences within a batch so the hash includes
/// an occurrence index (genuine same-day same-amount identical transactions
/// should still import once each).
pub fn assign_occurrence_indices(rows: &[StagingRow]) -> HashMap<usize, u32> {
    // key: (date_str, amount_minor, norm_payee) → next_index
    let mut counts: HashMap<String, u32> = HashMap::new();
    let mut result = HashMap::new();

    for (i, row) in rows.iter().enumerate() {
        if row.skipped {
            result.insert(i, 0);
            continue;
        }
        let key = format!(
            "{}|{}|{}",
            row.raw_date,
            row.amount_minor.unwrap_or(0),
            row.payee.as_deref().unwrap_or("").to_lowercase()
        );
        let idx = counts.entry(key).or_insert(0);
        result.insert(i, *idx);
        *idx += 1;
    }
    result
}
