use std::{env, net::SocketAddr};

use anyhow::{Context, Result, bail};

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
}

impl Config {
    pub fn from_env() -> Result<Self> {
        let host = env::var("HOST").unwrap_or_else(|_| "127.0.0.1".to_owned());
        let port = env::var("PORT").unwrap_or_else(|_| "8081".to_owned());
        let bind_addr = format!("{host}:{port}")
            .parse()
            .with_context(|| format!("invalid HOST/PORT combination: {host}:{port}"))?;

        let database_url = env::var("DATABASE_URL")
            .unwrap_or_else(|_| "postgres://expenser:expenser@127.0.0.1:5432/expenser".to_owned());

        let app_origin = env::var("APP_ORIGIN")
            .unwrap_or_else(|_| "http://localhost:5173".to_owned())
            .trim()
            .trim_end_matches('/')
            .to_owned();
        if !is_http_origin(&app_origin) {
            bail!(
                "APP_ORIGIN must be an absolute http(s) origin without a path, for example http://localhost:5173"
            );
        }

        let cookie_secure = match env::var("COOKIE_SECURE").unwrap_or_else(|_| "false".to_owned()) {
            value if value.eq_ignore_ascii_case("true") || value == "1" => true,
            value if value.eq_ignore_ascii_case("false") || value == "0" || value.is_empty() => {
                false
            }
            value => bail!("COOKIE_SECURE must be true or false, got {value:?}"),
        };

        let base_url = env::var("API_BASE_URL").unwrap_or_else(|_| app_origin.clone());

        Ok(Self {
            bind_addr,
            database_url,
            app_origin,
            cookie_secure,
            base_url,
        })
    }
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
    use super::is_http_origin;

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
