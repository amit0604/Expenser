//! Bank provider abstraction.
//!
//! The `BankProvider` trait defines the three operations every aggregator must
//! support: `link`, `sync`, and `revoke`.
//!
//! For M6 we ship one stub implementation (`StubProvider`) that works without
//! a real aggregator account — it generates fake transactions so the whole sync
//! pipeline can be exercised end-to-end.  Real providers (Plaid, Tink, etc.)
//! will implement the same trait.

use chrono::{NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

// ---------------------------------------------------------------------------
// Shared types
// ---------------------------------------------------------------------------

/// A single transaction fetched from a provider.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProviderTransaction {
    /// Provider-side unique ID; used as `external_id` for deduplication.
    pub external_id: String,
    pub booked_at: NaiveDate,
    /// Signed minor units: negative = debit/expense, positive = credit/income.
    pub amount_minor: i64,
    pub currency: String,
    pub payee: Option<String>,
    pub notes: Option<String>,
}

/// Token bundle returned by the OAuth consent flow.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TokenBundle {
    pub access_token: String,
    pub refresh_token: Option<String>,
    pub expires_at: Option<chrono::DateTime<Utc>>,
    /// Provider-side item/account reference stored in `bank_connections.external_ref`.
    pub external_ref: String,
    /// ISO-8601 datetime for when the user's consent expires, if applicable.
    pub consent_expires_at: Option<chrono::DateTime<Utc>>,
}

// ---------------------------------------------------------------------------
// Trait
// ---------------------------------------------------------------------------

/// Every bank aggregator plugin implements this trait.
#[allow(async_fn_in_trait)]
pub trait BankProvider: Send + Sync {
    /// Human-readable name, e.g. "Plaid".
    fn name(&self) -> &'static str;

    /// Begin an OAuth / consent link flow.
    /// Returns the URL to redirect the user to. `state` is generated and bound
    /// to the session by the caller (see `oauth_state`); providers must embed it
    /// verbatim and must never invent their own.
    async fn link_url(&self, redirect_uri: &str, state: &str) -> Result<String, String>;

    /// Complete the OAuth flow after the user returns.
    /// Returns the token bundle to store in `bank_connections`.
    async fn exchange_code(
        &self,
        code: &str,
        state: &str,
        redirect_uri: &str,
    ) -> Result<TokenBundle, String>;

    /// Fetch new transactions since `cursor` (provider-specific opaque string).
    /// Returns transactions and an updated cursor.
    async fn sync(
        &self,
        token_bundle: &TokenBundle,
        cursor: Option<&str>,
    ) -> Result<(Vec<ProviderTransaction>, String), String>;

    /// Revoke the token and disconnect the account.
    async fn revoke(&self, token_bundle: &TokenBundle) -> Result<(), String>;
}

// ---------------------------------------------------------------------------
// Stub provider (development / testing)
// ---------------------------------------------------------------------------

/// A no-op provider that generates deterministic fake transactions.
/// Used for local development and CI — no real credentials needed.
pub struct StubProvider;

impl BankProvider for StubProvider {
    fn name(&self) -> &'static str {
        "stub"
    }

    async fn link_url(&self, redirect_uri: &str, state: &str) -> Result<String, String> {
        // Return a fake redirect URL that echoes the caller-supplied state.
        Ok(format!("{redirect_uri}?code=stub_code&state={state}"))
    }

    async fn exchange_code(
        &self,
        _code: &str,
        _state: &str,
        _redirect_uri: &str,
    ) -> Result<TokenBundle, String> {
        Ok(TokenBundle {
            access_token: "stub_access".into(),
            refresh_token: Some("stub_refresh".into()),
            expires_at: None,
            external_ref: format!("stub_ref_{}", Uuid::new_v4()),
            consent_expires_at: None,
        })
    }

    async fn sync(
        &self,
        _token: &TokenBundle,
        cursor: Option<&str>,
    ) -> Result<(Vec<ProviderTransaction>, String), String> {
        // On first sync generate 3 fake transactions; subsequent syncs return none.
        let new_cursor = "stub_cursor_v2".to_owned();
        if cursor.is_some() {
            return Ok((vec![], new_cursor));
        }
        let today = Utc::now().date_naive();
        let txns = vec![
            ProviderTransaction {
                external_id: format!("stub_tx_1_{}", Uuid::new_v4()),
                booked_at: today,
                amount_minor: -4_50,
                currency: "USD".into(),
                payee: Some("Coffee Shop".into()),
                notes: None,
            },
            ProviderTransaction {
                external_id: format!("stub_tx_2_{}", Uuid::new_v4()),
                booked_at: today,
                amount_minor: 120_000,
                currency: "USD".into(),
                payee: Some("Employer Inc.".into()),
                notes: Some("Monthly salary".into()),
            },
            ProviderTransaction {
                external_id: format!("stub_tx_3_{}", Uuid::new_v4()),
                booked_at: today,
                amount_minor: -55_99,
                currency: "USD".into(),
                payee: Some("Electricity Board".into()),
                notes: None,
            },
        ];
        Ok((txns, new_cursor))
    }

    async fn revoke(&self, _token: &TokenBundle) -> Result<(), String> {
        Ok(())
    }
}
