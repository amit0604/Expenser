use std::{
    env,
    net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr},
};

use anyhow::{Context, Result, bail};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Environment {
    Development,
    Production,
}

/// A minimal CIDR block used to decide which peers may supply
/// `X-Forwarded-For`. Keeping this local avoids a dependency for a few lines of
/// bit masking.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IpNet {
    network: IpAddr,
    prefix: u8,
}

impl IpNet {
    pub fn parse(value: &str) -> Result<Self, String> {
        let value = value.trim();
        let (address, prefix) = value
            .split_once('/')
            .ok_or_else(|| format!("`{value}` is not a CIDR block"))?;
        let network: IpAddr = address
            .parse()
            .map_err(|_| format!("`{address}` is not an IP address"))?;
        let prefix: u8 = prefix
            .parse()
            .map_err(|_| format!("`{prefix}` is not a prefix length"))?;
        let max_prefix = match network {
            IpAddr::V4(_) => 32,
            IpAddr::V6(_) => 128,
        };
        if prefix > max_prefix {
            return Err(format!(
                "prefix /{prefix} is too large for {network} (max /{max_prefix})"
            ));
        }
        Ok(Self { network, prefix })
    }

    pub fn contains(&self, candidate: IpAddr) -> bool {
        match (self.network, candidate) {
            (IpAddr::V4(network), IpAddr::V4(candidate)) => {
                masked_v4(network, self.prefix) == masked_v4(candidate, self.prefix)
            }
            (IpAddr::V6(network), IpAddr::V6(candidate)) => {
                masked_v6(network, self.prefix) == masked_v6(candidate, self.prefix)
            }
            _ => false,
        }
    }
}

fn masked_v4(address: Ipv4Addr, prefix: u8) -> u32 {
    let raw = u32::from(address);
    if prefix == 0 {
        0
    } else {
        raw & (u32::MAX << (32 - prefix))
    }
}

fn masked_v6(address: Ipv6Addr, prefix: u8) -> u128 {
    let raw = u128::from(address);
    if prefix == 0 {
        0
    } else {
        raw & (u128::MAX << (128 - prefix))
    }
}

#[derive(Debug, Clone)]
pub struct Config {
    pub bind_addr: SocketAddr,
    pub database_url: String,
    /// Exact browser origin allowed to send mutating requests.
    pub app_origin: String,
    /// Set to true when the API is served behind HTTPS.
    pub cookie_secure: bool,
    /// Public base URL of the API, used to construct OAuth redirect URIs.
    /// Defaults to `APP_ORIGIN` when not set.
    pub base_url: String,
    pub environment: Environment,
    /// Peers allowed to supply `X-Forwarded-For`. Empty means every request is
    /// keyed by its TCP peer address and forwarded headers are ignored.
    pub trusted_proxy_cidrs: Vec<IpNet>,
    /// ISO country for the first production bank region (Wave 2: IL).
    pub bank_primary_country: String,
    /// When true, the stub demo provider is offered alongside real providers.
    pub enable_demo_bank_provider: bool,
    /// Salt Edge credentials when live IL bank linking is enabled.
    pub salt_edge: Option<crate::bank_sync::salt_edge::SaltEdgeConfig>,
    /// When true, `POST /api/auth/signup` creates a new household + owner.
    /// Defaults on in development; must be explicit in production.
    pub enable_public_signup: bool,
}

impl Config {
    pub fn from_env() -> Result<Self> {
        Self::from_lookup(|key| env::var(key).ok())
    }

    /// Testable constructor. Production guards are evaluated here so a
    /// misconfigured deployment fails before the listener opens.
    fn from_lookup<F>(lookup: F) -> Result<Self>
    where
        F: Fn(&str) -> Option<String>,
    {
        let environment = match value(&lookup, "APP_ENV")
            .unwrap_or_else(|| "development".to_owned())
            .to_ascii_lowercase()
            .as_str()
        {
            "development" | "dev" => Environment::Development,
            "production" | "prod" => Environment::Production,
            other => bail!("APP_ENV must be development or production, got {other:?}"),
        };
        let production = environment == Environment::Production;

        let host = value(&lookup, "HOST").unwrap_or_else(|| "127.0.0.1".to_owned());
        let port = value(&lookup, "PORT").unwrap_or_else(|| "8081".to_owned());
        let bind_addr = format!("{host}:{port}")
            .parse()
            .with_context(|| format!("invalid HOST/PORT combination: {host}:{port}"))?;

        let database_url = value(&lookup, "DATABASE_URL");
        if production && database_url.is_none() {
            bail!("DATABASE_URL must be set explicitly when APP_ENV=production");
        }
        let database_url = database_url
            .unwrap_or_else(|| "postgres://expenser:expenser@127.0.0.1:5432/expenser".to_owned());

        let app_origin = value(&lookup, "APP_ORIGIN");
        if production && app_origin.is_none() {
            bail!("APP_ORIGIN must be set explicitly when APP_ENV=production");
        }
        let app_origin = app_origin
            .unwrap_or_else(|| "http://localhost:5173".to_owned())
            .trim_end_matches('/')
            .to_owned();
        if !is_http_origin(&app_origin) {
            bail!(
                "APP_ORIGIN must be an absolute http(s) origin without a path, for example http://localhost:5173"
            );
        }
        if production && !app_origin.starts_with("https://") {
            bail!("APP_ORIGIN must use https:// when APP_ENV=production");
        }

        let cookie_secure = match value(&lookup, "COOKIE_SECURE")
            .unwrap_or_else(|| "false".to_owned())
        {
            value if value.eq_ignore_ascii_case("true") || value == "1" => true,
            value if value.eq_ignore_ascii_case("false") || value == "0" || value.is_empty() => {
                false
            }
            value => bail!("COOKIE_SECURE must be true or false, got {value:?}"),
        };
        if production && !cookie_secure {
            bail!("COOKIE_SECURE must be true when APP_ENV=production");
        }

        let base_url = value(&lookup, "API_BASE_URL").unwrap_or_else(|| app_origin.clone());
        if !is_http_origin(&base_url) {
            bail!("API_BASE_URL must be an absolute http(s) origin without a path");
        }
        if production && !base_url.starts_with("https://") {
            bail!("API_BASE_URL must use https:// when APP_ENV=production");
        }

        let trusted_proxy_cidrs = value(&lookup, "TRUSTED_PROXY_CIDRS")
            .map(|raw| parse_proxy_cidrs(&raw))
            .transpose()?
            .unwrap_or_default();

        let bank_primary_country = value(&lookup, "BANK_PRIMARY_COUNTRY")
            .unwrap_or_else(|| "IL".to_owned())
            .to_ascii_uppercase();
        if bank_primary_country.len() != 2 {
            bail!("BANK_PRIMARY_COUNTRY must be a 2-letter ISO country code");
        }

        let enable_demo_bank_provider = match value(&lookup, "ENABLE_DEMO_BANK_PROVIDER")
            .unwrap_or_else(|| {
                if production {
                    "false".to_owned()
                } else {
                    "true".to_owned()
                }
            }) {
            value if value.eq_ignore_ascii_case("true") || value == "1" => true,
            value if value.eq_ignore_ascii_case("false") || value == "0" => false,
            value => bail!("ENABLE_DEMO_BANK_PROVIDER must be true or false, got {value:?}"),
        };

        let salt_edge_app_id = value(&lookup, "SALT_EDGE_APP_ID");
        let salt_edge_secret = value(&lookup, "SALT_EDGE_SECRET");
        let salt_edge = match (salt_edge_app_id, salt_edge_secret) {
            (Some(app_id), Some(secret)) => {
                Some(crate::bank_sync::salt_edge::SaltEdgeConfig::from_parts(
                    app_id,
                    secret,
                    value(&lookup, "SALT_EDGE_BASE_URL"),
                ))
            }
            (None, None) => None,
            _ => bail!("SALT_EDGE_APP_ID and SALT_EDGE_SECRET must both be set, or both omitted"),
        };

        let enable_public_signup =
            match value(&lookup, "ENABLE_PUBLIC_SIGNUP").unwrap_or_else(|| {
                if production {
                    "false".to_owned()
                } else {
                    "true".to_owned()
                }
            }) {
                value if value.eq_ignore_ascii_case("true") || value == "1" => true,
                value if value.eq_ignore_ascii_case("false") || value == "0" => false,
                value => bail!("ENABLE_PUBLIC_SIGNUP must be true or false, got {value:?}"),
            };

        Ok(Self {
            bind_addr,
            database_url,
            app_origin,
            cookie_secure,
            base_url,
            environment,
            trusted_proxy_cidrs,
            bank_primary_country,
            enable_demo_bank_provider,
            salt_edge,
            enable_public_signup,
        })
    }

    pub fn salt_edge_enabled(&self) -> bool {
        self.salt_edge.is_some()
    }

    pub fn trusts_proxy(&self, peer: IpAddr) -> bool {
        self.trusted_proxy_cidrs
            .iter()
            .any(|network| network.contains(peer))
    }
}

fn value<F>(lookup: &F, key: &str) -> Option<String>
where
    F: Fn(&str) -> Option<String>,
{
    lookup(key)
        .map(|raw| raw.trim().to_owned())
        .filter(|raw| !raw.is_empty())
}

fn parse_proxy_cidrs(raw: &str) -> Result<Vec<IpNet>> {
    raw.split(',')
        .map(str::trim)
        .filter(|entry| !entry.is_empty())
        .map(|entry| {
            IpNet::parse(entry)
                .map_err(|message| anyhow::anyhow!("invalid TRUSTED_PROXY_CIDRS: {message}"))
        })
        .collect()
}

fn is_http_origin(value: &str) -> bool {
    let rest = value
        .strip_prefix("http://")
        .or_else(|| value.strip_prefix("https://"));

    let Some(rest) = rest else {
        return false;
    };

    !rest.is_empty()
        && !rest.contains('/')
        && !rest.contains('?')
        && !rest.contains('#')
        && !rest.chars().any(char::is_whitespace)
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::{Config, Environment, IpNet, is_http_origin};

    fn lookup(pairs: &[(&str, &str)]) -> impl Fn(&str) -> Option<String> {
        let map: HashMap<String, String> = pairs
            .iter()
            .map(|(key, value)| ((*key).to_owned(), (*value).to_owned()))
            .collect();
        move |key| map.get(key).cloned()
    }

    fn production_env() -> Vec<(&'static str, &'static str)> {
        vec![
            ("APP_ENV", "production"),
            (
                "DATABASE_URL",
                "postgres://expenser:expenser@postgres:5432/expenser",
            ),
            ("APP_ORIGIN", "https://expenser.example.com"),
            ("COOKIE_SECURE", "true"),
        ]
    }

    #[test]
    fn development_defaults_are_allowed() {
        let config = Config::from_lookup(lookup(&[])).expect("development defaults should parse");
        assert_eq!(config.environment, Environment::Development);
        assert!(!config.cookie_secure);
        assert!(config.trusted_proxy_cidrs.is_empty());
        assert_eq!(config.bank_primary_country, "IL");
        assert!(config.enable_demo_bank_provider);
        assert!(config.salt_edge.is_none());
        assert!(config.enable_public_signup);
    }

    #[test]
    fn salt_edge_requires_both_credentials() {
        let error = Config::from_lookup(lookup(&[("SALT_EDGE_APP_ID", "app")])).unwrap_err();
        assert!(error.to_string().contains("SALT_EDGE"));

        let config = Config::from_lookup(lookup(&[
            ("SALT_EDGE_APP_ID", "app"),
            ("SALT_EDGE_SECRET", "secret"),
        ]))
        .expect("paired Salt Edge secrets should parse");
        assert!(config.salt_edge_enabled());
    }

    #[test]
    fn production_disables_demo_bank_by_default() {
        let config = Config::from_lookup(lookup(&production_env()))
            .expect("complete production config should parse");
        assert!(!config.enable_demo_bank_provider);
        assert!(!config.enable_public_signup);
    }

    #[test]
    fn production_requires_https_origin_and_secure_cookies() {
        let config = Config::from_lookup(lookup(&production_env()))
            .expect("complete production config should parse");
        assert_eq!(config.environment, Environment::Production);
        assert!(config.cookie_secure);

        let mut insecure_origin = production_env();
        insecure_origin[2] = ("APP_ORIGIN", "http://expenser.example.com");
        let error = Config::from_lookup(lookup(&insecure_origin)).unwrap_err();
        assert!(error.to_string().contains("https://"));

        let mut insecure_cookie = production_env();
        insecure_cookie[3] = ("COOKIE_SECURE", "false");
        let error = Config::from_lookup(lookup(&insecure_cookie)).unwrap_err();
        assert!(error.to_string().contains("COOKIE_SECURE"));
    }

    #[test]
    fn production_requires_explicit_database_and_origin() {
        let without_database: Vec<(&str, &str)> = production_env()
            .into_iter()
            .filter(|(key, _)| *key != "DATABASE_URL")
            .collect();
        let error = Config::from_lookup(lookup(&without_database)).unwrap_err();
        assert!(error.to_string().contains("DATABASE_URL"));

        let without_origin: Vec<(&str, &str)> = production_env()
            .into_iter()
            .filter(|(key, _)| *key != "APP_ORIGIN")
            .collect();
        let error = Config::from_lookup(lookup(&without_origin)).unwrap_err();
        assert!(error.to_string().contains("APP_ORIGIN"));
    }

    #[test]
    fn trusted_proxies_parse_as_cidrs() {
        let mut env = production_env();
        env.push(("TRUSTED_PROXY_CIDRS", "172.28.0.0/24, 2001:db8::/32"));
        let config = Config::from_lookup(lookup(&env)).expect("valid proxy CIDRs should parse");
        assert!(config.trusts_proxy("172.28.0.7".parse().unwrap()));
        assert!(!config.trusts_proxy("172.29.0.7".parse().unwrap()));
        assert!(config.trusts_proxy("2001:db8::1".parse().unwrap()));

        let mut invalid = production_env();
        invalid.push(("TRUSTED_PROXY_CIDRS", "not-a-cidr"));
        let error = Config::from_lookup(lookup(&invalid)).unwrap_err();
        assert!(error.to_string().contains("TRUSTED_PROXY_CIDRS"));
    }

    #[test]
    fn cidr_matching_handles_prefix_boundaries() {
        let network = IpNet::parse("10.0.0.0/8").expect("cidr");
        assert!(network.contains("10.255.255.255".parse().unwrap()));
        assert!(!network.contains("11.0.0.0".parse().unwrap()));

        let all_v4 = IpNet::parse("0.0.0.0/0").expect("cidr");
        assert!(all_v4.contains("203.0.113.9".parse().unwrap()));

        let v6 = IpNet::parse("2001:db8::/32").expect("cidr");
        assert!(v6.contains("2001:db8:ffff::1".parse().unwrap()));
        assert!(!v6.contains("2001:db9::1".parse().unwrap()));
        assert!(!v6.contains("10.0.0.1".parse().unwrap()));
    }

    #[test]
    fn accepts_plain_http_origins() {
        assert!(is_http_origin("http://localhost:5173"));
        assert!(is_http_origin("https://expenser.example.com"));
        assert!(is_http_origin("http://[::1]:5173"));
    }

    #[test]
    fn rejects_paths_and_missing_schemes() {
        assert!(!is_http_origin("localhost:5173"));
        assert!(!is_http_origin("http://localhost:5173/app"));
        assert!(!is_http_origin("http://localhost:5173/"));
        assert!(!is_http_origin("http://"));
    }
}
