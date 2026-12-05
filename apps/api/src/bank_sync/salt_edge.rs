//! Salt Edge (Wave 2) — first real aggregator for **IL**.
//!
//! Scaffold talks to Salt Edge API v5 when `SALT_EDGE_APP_ID` + `SALT_EDGE_SECRET`
//! are set. Without credentials the provider is disabled at selection time.
//!
//! Flow mapping onto [`super::provider::BankProvider`]:
//! - `link_url` → ensure customer + create connect session → `connect_url`
//! - `exchange_code` → treat `code` as Salt Edge `connection_id`
//! - `sync` → list transactions for that connection
//! - `revoke` → remove connection

use chrono::{NaiveDate, Utc};
use reqwest::Client;
use serde::Deserialize;
use serde_json::json;
use uuid::Uuid;

use super::provider::{BankProvider, ProviderTransaction, TokenBundle};

const DEFAULT_BASE_URL: &str = "https://www.saltedge.com/api/v5";

#[derive(Debug, Clone)]
pub struct SaltEdgeConfig {
    pub app_id: String,
    pub secret: String,
    pub base_url: String,
}

impl SaltEdgeConfig {
    pub fn from_parts(app_id: String, secret: String, base_url: Option<String>) -> Self {
        Self {
            app_id,
            secret,
            base_url: base_url.unwrap_or_else(|| DEFAULT_BASE_URL.to_owned()),
        }
    }
}

#[derive(Debug, Clone)]
pub struct SaltEdgeProvider {
    config: SaltEdgeConfig,
    /// Stable customer identifier we register with Salt Edge (household UUID).
    customer_identifier: String,
    http: Client,
}

impl SaltEdgeProvider {
    pub fn new(config: SaltEdgeConfig, household_id: Uuid) -> Self {
        Self {
            config,
            customer_identifier: household_id.to_string(),
            http: Client::new(),
        }
    }

    fn authed(&self, request: reqwest::RequestBuilder) -> reqwest::RequestBuilder {
        request
            .header("App-id", &self.config.app_id)
            .header("Secret", &self.config.secret)
            .header("Accept", "application/json")
            .header("Content-Type", "application/json")
    }

    async fn ensure_customer(&self) -> Result<String, String> {
        #[derive(Debug, Deserialize)]
        struct CustomerData {
            id: String,
        }
        #[derive(Debug, Deserialize)]
        struct CustomerEnvelope {
            data: CustomerData,
        }

        let create = self
            .authed(self.http.post(format!(
                "{}/customers",
                self.config.base_url.trim_end_matches('/')
            )))
            .json(&json!({ "data": { "identifier": self.customer_identifier } }))
            .send()
            .await
            .map_err(|e| format!("saltedge customers create: {e}"))?;

        if create.status().is_success() {
            let body: CustomerEnvelope = create
                .json()
                .await
                .map_err(|e| format!("saltedge customers create body: {e}"))?;
            return Ok(body.data.id);
        }

        // Customer may already exist — look it up by identifier.
        let listed = self
            .authed(self.http.get(format!(
                "{}/customers?identifier={}",
                self.config.base_url.trim_end_matches('/'),
                urlencoding_encode(&self.customer_identifier)
            )))
            .send()
            .await
            .map_err(|e| format!("saltedge customers list: {e}"))?;

        if !listed.status().is_success() {
            return Err(format!(
                "saltedge customers lookup failed with HTTP {}",
                listed.status()
            ));
        }

        #[derive(Debug, Deserialize)]
        struct ListEnvelope {
            data: Vec<CustomerData>,
        }
        let body: ListEnvelope = listed
            .json()
            .await
            .map_err(|e| format!("saltedge customers list body: {e}"))?;
        body.data
            .into_iter()
            .next()
            .map(|c| c.id)
            .ok_or_else(|| "saltedge customer not found after create conflict".to_owned())
    }
}

impl BankProvider for SaltEdgeProvider {
    fn name(&self) -> &'static str {
        "saltedge"
    }

    async fn link_url(&self, redirect_uri: &str, state: &str) -> Result<String, String> {
        let customer_id = self.ensure_customer().await?;
        let return_to = format!("{redirect_uri}?state={}", urlencoding_encode(state));

        #[derive(Debug, Deserialize)]
        struct SessionData {
            connect_url: String,
        }
        #[derive(Debug, Deserialize)]
        struct SessionEnvelope {
            data: SessionData,
        }

        let response = self
            .authed(self.http.post(format!(
                "{}/connect_sessions/create",
                self.config.base_url.trim_end_matches('/')
            )))
            .json(&json!({
                "data": {
                    "customer_id": customer_id,
                    "consent": {
                        "scopes": ["accounts", "transactions"]
                    },
                    "attempt": {
                        "return_to": return_to
                    }
                }
            }))
            .send()
            .await
            .map_err(|e| format!("saltedge connect_sessions: {e}"))?;

        if !response.status().is_success() {
            return Err(format!(
                "saltedge connect_sessions failed with HTTP {}",
                response.status()
            ));
        }

        let body: SessionEnvelope = response
            .json()
            .await
            .map_err(|e| format!("saltedge connect_sessions body: {e}"))?;
        Ok(body.data.connect_url)
    }

    async fn exchange_code(
        &self,
        code: &str,
        _state: &str,
        _redirect_uri: &str,
    ) -> Result<TokenBundle, String> {
        // Salt Edge Connect returns a connection_id; we store it as external_ref
        // and keep app credentials out of the encrypted blob (only connection id).
        if code.trim().is_empty() {
            return Err("missing Salt Edge connection id".to_owned());
        }

        Ok(TokenBundle {
            access_token: code.to_owned(),
            refresh_token: None,
            expires_at: None,
            external_ref: code.to_owned(),
            consent_expires_at: None,
        })
    }

    async fn sync(
        &self,
        token: &TokenBundle,
        cursor: Option<&str>,
    ) -> Result<(Vec<ProviderTransaction>, String), String> {
        let connection_id = &token.external_ref;

        #[derive(Debug, Deserialize)]
        struct TxAttrs {
            id: String,
            made_on: String,
            amount: String,
            currency_code: String,
            description: Option<String>,
        }
        #[derive(Debug, Deserialize)]
        struct TxRow {
            id: String,
            attributes: TxAttrs,
        }
        #[derive(Debug, Deserialize)]
        struct TxEnvelope {
            data: Vec<TxRow>,
        }

        let base = self.config.base_url.trim_end_matches('/');
        let mut url = format!(
            "{base}/transactions?connection_id={}",
            urlencoding_encode(connection_id)
        );
        if let Some(from_id) = cursor {
            url.push_str("&from_id=");
            url.push_str(&urlencoding_encode(from_id));
        }

        let response = self
            .authed(self.http.get(url))
            .send()
            .await
            .map_err(|e| format!("saltedge transactions: {e}"))?;
        if !response.status().is_success() {
            return Err(format!(
                "saltedge transactions failed with HTTP {}",
                response.status()
            ));
        }

        let body: TxEnvelope = response
            .json()
            .await
            .map_err(|e| format!("saltedge transactions body: {e}"))?;

        let mut out = Vec::with_capacity(body.data.len());
        let mut next_cursor = cursor.unwrap_or("").to_owned();
        for row in body.data {
            let booked_at = NaiveDate::parse_from_str(&row.attributes.made_on, "%Y-%m-%d")
                .unwrap_or_else(|_| Utc::now().date_naive());
            let amount_minor = parse_amount_to_minor(&row.attributes.amount);
            out.push(ProviderTransaction {
                external_id: row.attributes.id.clone(),
                booked_at,
                amount_minor,
                currency: row.attributes.currency_code,
                payee: row.attributes.description.clone(),
                notes: None,
            });
            next_cursor = row.id;
        }

        Ok((out, next_cursor))
    }

    async fn revoke(&self, token: &TokenBundle) -> Result<(), String> {
        let response = self
            .authed(self.http.delete(format!(
                "{}/connections/{}",
                self.config.base_url.trim_end_matches('/'),
                token.external_ref
            )))
            .send()
            .await
            .map_err(|e| format!("saltedge revoke: {e}"))?;

        if response.status().is_success() || response.status().as_u16() == 404 {
            return Ok(());
        }
        Err(format!(
            "saltedge revoke failed with HTTP {}",
            response.status()
        ))
    }
}

fn parse_amount_to_minor(raw: &str) -> i64 {
    // Salt Edge amounts are decimal strings (e.g. "-12.34"). Convert to minor units.
    let trimmed = raw.trim();
    let negative = trimmed.starts_with('-');
    let unsigned = trimmed.trim_start_matches('+').trim_start_matches('-');
    let parts: Vec<&str> = unsigned.split('.').collect();
    let whole: i64 = parts.first().and_then(|p| p.parse().ok()).unwrap_or(0);
    let frac = parts.get(1).copied().unwrap_or("0");
    let frac_padded = format!("{frac:0<2}");
    let cents: i64 = frac_padded
        .chars()
        .take(2)
        .collect::<String>()
        .parse()
        .unwrap_or(0);
    let minor = whole.saturating_mul(100).saturating_add(cents);
    if negative { -minor } else { minor }
}

fn urlencoding_encode(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for b in value.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char);
            }
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::{parse_amount_to_minor, urlencoding_encode};

    #[test]
    fn parses_decimal_amounts_to_minor_units() {
        assert_eq!(parse_amount_to_minor("12.34"), 1234);
        assert_eq!(parse_amount_to_minor("-4.5"), -450);
        assert_eq!(parse_amount_to_minor("100"), 10000);
    }

    #[test]
    fn encodes_state_for_return_to() {
        assert_eq!(urlencoding_encode("abc"), "abc");
        assert!(urlencoding_encode("a b").contains('%'));
    }
}
