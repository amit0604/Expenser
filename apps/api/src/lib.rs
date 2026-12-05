pub mod accounts;
pub mod audit;
pub mod auth;
pub mod bank_sync;
pub mod budgets;
pub mod config;
pub mod dashboard;
pub mod error;
pub mod goals;
pub mod health;
pub mod household_rls;
pub mod household_scope;
pub mod households;
pub mod imports;
pub mod mail;
pub mod rate_limit;
pub mod recurring;
pub mod steering;
pub mod totp;
pub mod transactions;
pub mod validation;

use std::{sync::Arc, time::Instant};

use axum::{
    Router,
    extract::Request,
    http::{HeaderValue, header},
    middleware::{self, Next},
    response::Response,
    routing::{delete, get, patch, post},
};
use sqlx::PgPool;
use tower_http::trace::TraceLayer;
use uuid::Uuid;

use crate::{config::Config, error::ApiError, rate_limit::RateLimiter};

/// Runtime migration runner. Integration tests use this via `#[sqlx::test]`.
pub static MIGRATOR: sqlx::migrate::Migrator = sqlx::migrate!("./migrations");

#[derive(Clone)]
pub struct AppState {
    pub db: PgPool,
    pub config: Arc<Config>,
    pub rate_limiter: Arc<RateLimiter>,
    /// AES-256-GCM key ring for bank tokens and TOTP secrets (versioned + AAD).
    pub bank_keys: Arc<bank_sync::encryption::KeyRing>,
    pub mailer: mail::Mailer,
}

impl AppState {
    pub fn new(db: PgPool, config: Config, bank_keys: bank_sync::encryption::KeyRing) -> Self {
        Self {
            db,
            config: Arc::new(config),
            rate_limiter: Arc::new(RateLimiter::new()),
            bank_keys: Arc::new(bank_keys),
            mailer: mail::Mailer::Log,
        }
    }
}

pub fn app(state: AppState) -> Router {
    Router::new()
        .route("/api/health", get(health::health))
        .route("/api/ready", get(health::ready))
        .route("/api/setup/status", get(auth::routes::setup_status))
        .route("/api/setup", post(auth::routes::setup))
        .route("/api/auth/login", post(auth::routes::login))
        .route("/api/auth/signup", post(auth::public::signup))
        .route("/api/auth/verify-email", post(auth::public::verify_email))
        .route(
            "/api/auth/forgot-password",
            post(auth::public::forgot_password),
        )
        .route(
            "/api/auth/reset-password",
            post(auth::public::reset_password),
        )
        .route("/api/auth/me", get(auth::routes::me))
        .route("/api/auth/logout", post(auth::routes::logout))
        .route("/api/auth/logout-all", post(auth::routes::logout_all))
        .route("/api/auth/sessions", get(auth::routes::list_sessions))
        .route(
            "/api/auth/sessions/revoke-others",
            post(auth::routes::revoke_other_sessions),
        )
        .route(
            "/api/auth/sessions/{id}",
            delete(auth::routes::revoke_session),
        )
        .route("/api/auth/totp/status", get(totp::routes::status))
        .route("/api/auth/totp/setup", post(totp::routes::setup))
        .route("/api/auth/totp/enable", post(totp::routes::enable))
        .route("/api/auth/totp/disable", post(totp::routes::disable))
        .route(
            "/api/household/members",
            get(households::routes::list_members),
        )
        .route("/api/me", patch(auth::routes::update_me))
        .route("/api/household", patch(auth::routes::update_household))
        // M2: accounts
        .route("/api/accounts", get(accounts::routes::list_accounts))
        .route("/api/accounts", post(accounts::routes::create_account))
        .route("/api/accounts/{id}", get(accounts::routes::get_account))
        .route(
            "/api/accounts/{id}",
            patch(accounts::routes::update_account),
        )
        .route(
            "/api/accounts/{id}/archive",
            post(accounts::routes::archive_account),
        )
        // M2: transactions
        .route(
            "/api/transactions",
            get(transactions::routes::list_transactions),
        )
        .route(
            "/api/transactions",
            post(transactions::routes::create_transaction),
        )
        .route(
            "/api/transactions/transfer",
            post(transactions::routes::create_transfer),
        )
        .route(
            "/api/transactions/{id}",
            get(transactions::routes::get_transaction),
        )
        .route(
            "/api/transactions/{id}",
            patch(transactions::routes::update_transaction),
        )
        .route(
            "/api/transactions/{id}",
            delete(transactions::routes::delete_transaction),
        )
        // M3: import profiles
        .route("/api/imports/profiles", get(imports::routes::list_profiles))
        .route(
            "/api/imports/profiles",
            post(imports::routes::create_profile),
        )
        .route(
            "/api/imports/profiles/{id}",
            get(imports::routes::get_profile),
        )
        .route(
            "/api/imports/profiles/{id}",
            patch(imports::routes::update_profile),
        )
        .route(
            "/api/imports/profiles/{id}",
            delete(imports::routes::delete_profile),
        )
        // M3: import batches
        .route("/api/imports/batches", get(imports::routes::list_batches))
        // M3: upload → preview
        .route("/api/imports/preview", post(imports::routes::preview))
        // M3: commit
        .route("/api/imports/commit", post(imports::routes::commit))
        // M4: dashboard
        .route("/api/dashboard", get(dashboard::routes::summary))
        // M5: budgets
        .route("/api/budgets", get(budgets::routes::list_budgets))
        .route("/api/budgets", post(budgets::routes::upsert_budget))
        .route("/api/budgets/{id}", delete(budgets::routes::delete_budget))
        // M5: goals
        .route("/api/goals", get(goals::routes::list_goals))
        .route("/api/goals", post(goals::routes::create_goal))
        .route("/api/goals/{id}", patch(goals::routes::update_goal))
        .route("/api/goals/{id}", delete(goals::routes::delete_goal))
        // M5: recurring rules
        .route("/api/recurring", get(recurring::routes::list_rules))
        .route("/api/recurring", post(recurring::routes::create_rule))
        .route("/api/recurring/upcoming", get(recurring::routes::upcoming))
        .route(
            "/api/recurring/{id}",
            delete(recurring::routes::delete_rule),
        )
        // M5: safe-to-spend
        .route(
            "/api/steering/safe-to-spend",
            get(steering::routes::safe_to_spend),
        )
        // M6: bank sync
        .route(
            "/api/bank-sync/connections",
            get(bank_sync::routes::list_connections),
        )
        .route(
            "/api/bank-sync/connections/{id}/jobs",
            get(bank_sync::routes::list_sync_jobs),
        )
        .route(
            "/api/bank-sync/providers",
            get(bank_sync::routes::list_providers),
        )
        .route(
            "/api/bank-sync/callback",
            get(bank_sync::routes::oauth_callback),
        )
        .route("/api/bank-sync/link", post(bank_sync::routes::link))
        .route("/api/bank-sync/connect", post(bank_sync::routes::connect))
        .route(
            "/api/bank-sync/connections/{id}/sync",
            post(bank_sync::routes::sync_now),
        )
        .route(
            "/api/bank-sync/connections/{id}",
            delete(bank_sync::routes::revoke),
        )
        .fallback(not_found)
        .with_state(state.clone())
        // Layers are applied from the inside out: CSRF is innermost, then origin
        // checks, so every response still receives the security and cache headers
        // and a foreign origin is rejected before the CSRF token is examined.
        .layer(middleware::from_fn(auth::csrf::enforce_csrf))
        .layer(middleware::from_fn_with_state(
            state,
            auth::origin::enforce_origin,
        ))
        .layer(middleware::from_fn(security_headers))
        .layer(
            TraceLayer::new_for_http().make_span_with(|request: &Request| {
                let request_id = request
                    .extensions()
                    .get::<RequestId>()
                    .map(|id| id.0.as_str())
                    .unwrap_or("unknown");
                tracing::info_span!(
                    "http.request",
                    request_id,
                    method = %request.method(),
                    path = %request.uri().path(),
                )
            }),
        )
        .layer(middleware::from_fn(request_context))
}

async fn not_found() -> ApiError {
    ApiError::not_found()
}

#[derive(Debug, Clone)]
pub struct RequestId(pub String);

async fn request_context(mut request: Request, next: Next) -> Response {
    let request_id = request
        .headers()
        .get("x-request-id")
        .and_then(|value| value.to_str().ok())
        .and_then(|value| Uuid::parse_str(value).ok())
        .map(|uuid| uuid.to_string())
        .unwrap_or_else(|| Uuid::new_v4().to_string());

    request
        .extensions_mut()
        .insert(RequestId(request_id.clone()));

    let started = Instant::now();
    let method = request.method().clone();
    let path = request.uri().path().to_owned();
    let mut response = next.run(request).await;

    if let Ok(value) = HeaderValue::from_str(&request_id) {
        response.headers_mut().insert("x-request-id", value);
    }

    tracing::debug!(
        request_id = %request_id,
        method = %method,
        path = %path,
        status = %response.status(),
        elapsed_ms = started.elapsed().as_millis() as u64,
        "request finished"
    );

    response
}

async fn security_headers(request: Request, next: Next) -> Response {
    let mut response = next.run(request).await;
    let headers = response.headers_mut();

    headers.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    headers.insert(
        header::REFERRER_POLICY,
        HeaderValue::from_static("no-referrer"),
    );
    headers.insert(header::X_FRAME_OPTIONS, HeaderValue::from_static("DENY"));
    headers.insert(
        header::CONTENT_SECURITY_POLICY,
        HeaderValue::from_static("default-src 'none'; frame-ancestors 'none'; base-uri 'none'"),
    );
    headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    headers.insert(
        header::HeaderName::from_static("permissions-policy"),
        HeaderValue::from_static("camera=(), microphone=(), geolocation=()"),
    );

    response
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use axum::{
        body::Body,
        http::{Request, StatusCode},
    };
    use http_body_util::BodyExt;
    use sqlx::postgres::PgPoolOptions;
    use tower::ServiceExt;

    use super::{AppState, app};
    use crate::{
        config::{Config, Environment},
        rate_limit::RateLimiter,
    };

    fn test_state() -> AppState {
        let db = PgPoolOptions::new()
            .connect_lazy("postgres://expenser:expenser@127.0.0.1:5432/expenser")
            .expect("test database URL should be valid");

        AppState {
            db,
            config: Arc::new(Config {
                bind_addr: "127.0.0.1:8081"
                    .parse()
                    .expect("test bind address should parse"),
                database_url: "postgres://expenser:expenser@127.0.0.1:5432/expenser".to_owned(),
                app_origin: "http://localhost:5173".to_owned(),
                cookie_secure: false,
                base_url: "http://localhost:8081".to_owned(),
                environment: Environment::Development,
                trusted_proxy_cidrs: Vec::new(),
                bank_primary_country: "IL".to_owned(),
                enable_demo_bank_provider: true,
                salt_edge: None,
                enable_public_signup: true,
            }),
            mailer: crate::mail::Mailer::Log,
            rate_limiter: Arc::new(RateLimiter::new()),
            bank_keys: Arc::new(crate::bank_sync::encryption::KeyRing::from_current(
                [9u8; 32],
            )),
        }
    }

    #[tokio::test]
    async fn health_returns_ok() {
        let response = app(test_state())
            .oneshot(
                Request::builder()
                    .uri("/api/health")
                    .body(Body::empty())
                    .expect("request should build"),
            )
            .await
            .expect("router should respond");

        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(
            response.headers().get("x-content-type-options").unwrap(),
            "nosniff"
        );
        assert_eq!(response.headers().get("cache-control").unwrap(), "no-store");

        let body = response
            .into_body()
            .collect()
            .await
            .expect("body should collect")
            .to_bytes();
        let json: serde_json::Value =
            serde_json::from_slice(&body).expect("body should be valid JSON");

        assert_eq!(json["status"], "ok");
        assert_eq!(json["service"], "expenser-api");
    }

    #[tokio::test]
    async fn mutating_route_without_origin_is_rejected() {
        let response = app(test_state())
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/setup")
                    .header("content-type", "application/json")
                    .body(Body::from("{}"))
                    .expect("request should build"),
            )
            .await
            .expect("router should respond");

        assert_eq!(response.status(), StatusCode::FORBIDDEN);
        assert_eq!(response.headers().get("x-frame-options").unwrap(), "DENY");
    }

    // ---- CSRF matrix -----------------------------------------------------

    const ORIGIN: &str = "http://localhost:5173";
    const TOKEN: &str = "csrf-token-value-0123456789abcdefghijklmnop";
    const ID: &str = "00000000-0000-0000-0000-000000000001";

    /// Every mutating route behind a session. The completeness test below fails
    /// if a mutating route is added to `app()` without being listed here.
    const AUTHENTICATED_MUTATING_ROUTES: &[(&str, &str)] = &[
        ("POST", "/api/auth/logout"),
        ("POST", "/api/auth/logout-all"),
        ("POST", "/api/auth/sessions/revoke-others"),
        ("DELETE", "/api/auth/sessions/{id}"),
        ("POST", "/api/auth/totp/setup"),
        ("POST", "/api/auth/totp/enable"),
        ("POST", "/api/auth/totp/disable"),
        ("PATCH", "/api/me"),
        ("PATCH", "/api/household"),
        ("POST", "/api/accounts"),
        ("PATCH", "/api/accounts/{id}"),
        ("POST", "/api/accounts/{id}/archive"),
        ("POST", "/api/transactions"),
        ("POST", "/api/transactions/transfer"),
        ("PATCH", "/api/transactions/{id}"),
        ("DELETE", "/api/transactions/{id}"),
        ("POST", "/api/imports/profiles"),
        ("PATCH", "/api/imports/profiles/{id}"),
        ("DELETE", "/api/imports/profiles/{id}"),
        ("POST", "/api/imports/preview"),
        ("POST", "/api/imports/commit"),
        ("POST", "/api/budgets"),
        ("DELETE", "/api/budgets/{id}"),
        ("POST", "/api/goals"),
        ("PATCH", "/api/goals/{id}"),
        ("DELETE", "/api/goals/{id}"),
        ("POST", "/api/recurring"),
        ("DELETE", "/api/recurring/{id}"),
        ("POST", "/api/bank-sync/link"),
        ("POST", "/api/bank-sync/connect"),
        ("POST", "/api/bank-sync/connections/{id}/sync"),
        ("DELETE", "/api/bank-sync/connections/{id}"),
        // GET /api/bank-sync/providers and /callback are non-mutating.
    ];

    /// Pre-session mutating routes: origin-checked, but no CSRF token exists yet.
    const EXEMPT_MUTATING_ROUTES: &[(&str, &str)] = &[
        ("POST", "/api/setup"),
        ("POST", "/api/auth/login"),
        ("POST", "/api/auth/signup"),
        ("POST", "/api/auth/verify-email"),
        ("POST", "/api/auth/forgot-password"),
        ("POST", "/api/auth/reset-password"),
    ];

    fn concrete(path: &str) -> String {
        path.replace("{id}", ID)
    }

    /// Send a body-less request and return `(status, error code)`.
    async fn send(
        method: &str,
        path: &str,
        origin: Option<&str>,
        cookie: Option<&str>,
        header: Option<&str>,
    ) -> (StatusCode, String) {
        let mut builder = Request::builder()
            .method(method)
            .uri(concrete(path))
            .header("content-type", "application/json");
        if let Some(origin) = origin {
            builder = builder.header("origin", origin);
        }
        if let Some(cookie) = cookie {
            builder = builder.header("cookie", cookie);
        }
        if let Some(header) = header {
            builder = builder.header("x-csrf-token", header);
        }

        let response = app(test_state())
            .oneshot(builder.body(Body::empty()).expect("request should build"))
            .await
            .expect("router should respond");
        let status = response.status();
        let bytes = response
            .into_body()
            .collect()
            .await
            .expect("body should collect")
            .to_bytes();
        let code = serde_json::from_slice::<serde_json::Value>(&bytes)
            .ok()
            .and_then(|json| json["error"]["code"].as_str().map(str::to_owned))
            .unwrap_or_default();
        (status, code)
    }

    fn csrf_cookie(value: &str) -> String {
        format!("expenser_csrf={value}")
    }

    #[tokio::test]
    async fn csrf_matrix_rejects_missing_and_invalid_tokens_on_every_mutating_route() {
        let valid_cookie = csrf_cookie(TOKEN);
        let other_cookie = csrf_cookie("some-other-token-value");
        let session_only = "expenser_session=abc".to_owned();
        let legacy_cookie = format!("x-csrf-token={TOKEN}");

        let cases: Vec<(&str, Option<&str>, Option<&str>)> = vec![
            // missing
            ("no cookie, no header", None, None),
            ("session cookie only", Some(session_only.as_str()), None),
            ("cookie without header", Some(valid_cookie.as_str()), None),
            ("header without cookie", None, Some(TOKEN)),
            ("empty cookie and header", Some("expenser_csrf="), Some("")),
            // invalid
            (
                "header does not match cookie",
                Some(valid_cookie.as_str()),
                Some("wrong-token"),
            ),
            (
                "cookie does not match header",
                Some(other_cookie.as_str()),
                Some(TOKEN),
            ),
            (
                "legacy x-csrf-token cookie name",
                Some(legacy_cookie.as_str()),
                Some(TOKEN),
            ),
        ];

        for (method, path) in AUTHENTICATED_MUTATING_ROUTES {
            for (label, cookie, header) in &cases {
                let (status, code) = send(method, path, Some(ORIGIN), *cookie, *header).await;
                assert_eq!(
                    (status, code.as_str()),
                    (StatusCode::FORBIDDEN, "csrf_invalid"),
                    "{method} {path} ({label}) must be rejected with csrf_invalid"
                );
            }
        }
    }

    #[tokio::test]
    async fn csrf_matrix_valid_token_reaches_the_handler() {
        let cookie = csrf_cookie(TOKEN);

        for (method, path) in AUTHENTICATED_MUTATING_ROUTES {
            let (status, code) = send(
                method,
                path,
                Some(ORIGIN),
                Some(cookie.as_str()),
                Some(TOKEN),
            )
            .await;
            assert_ne!(
                code, "csrf_invalid",
                "{method} {path} rejected a valid CSRF token (status {status})"
            );
            assert_ne!(
                code, "invalid_origin",
                "{method} {path} rejected a valid origin (status {status})"
            );
        }
    }

    #[tokio::test]
    async fn csrf_matrix_origin_is_still_checked_before_csrf() {
        let cookie = csrf_cookie(TOKEN);

        for (method, path) in AUTHENTICATED_MUTATING_ROUTES
            .iter()
            .chain(EXEMPT_MUTATING_ROUTES)
        {
            for origin in [None, Some("https://evil.example")] {
                // A perfectly valid CSRF pair must not bypass the Origin check.
                let (status, code) =
                    send(method, path, origin, Some(cookie.as_str()), Some(TOKEN)).await;
                assert_eq!(
                    (status, code.as_str()),
                    (StatusCode::FORBIDDEN, "invalid_origin"),
                    "{method} {path} (origin {origin:?}) must fail the origin check"
                );
            }
        }
    }

    #[tokio::test]
    async fn csrf_exempt_pre_session_routes_do_not_require_a_token() {
        for (method, path) in EXEMPT_MUTATING_ROUTES {
            let (_, code) = send(method, path, Some(ORIGIN), None, None).await;
            assert_ne!(
                code, "csrf_invalid",
                "{method} {path} is pre-session and must not require CSRF"
            );
        }
    }

    #[tokio::test]
    async fn csrf_is_not_required_for_safe_methods() {
        let (status, _) = send("GET", "/api/health", None, None, None).await;
        assert_eq!(status, StatusCode::OK);

        // Authenticated GET routes fail with 401, never csrf_invalid.
        let (status, code) = send("GET", "/api/accounts", None, None, None).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED);
        assert_eq!(code, "unauthenticated");
    }

    #[tokio::test]
    async fn csrf_applies_to_unknown_mutating_paths_by_default() {
        let (status, code) = send("POST", "/api/not-a-route", Some(ORIGIN), None, None).await;
        assert_eq!(
            (status, code.as_str()),
            (StatusCode::FORBIDDEN, "csrf_invalid")
        );
    }

    #[test]
    fn csrf_route_table_covers_every_mutating_route() {
        // Source-level guard: every mutating `.route(..)` in `app()` must be
        // listed in the matrix tables above.
        let source = include_str!("lib.rs");
        let router = source
            .split("pub fn app(")
            .nth(1)
            .and_then(|rest| rest.split("fn not_found").next())
            .expect("router source should be present");

        let mut declared: Vec<(String, String)> = Vec::new();
        let mut path: Option<String> = None;
        for line in router.lines() {
            let line = line.trim();
            if let Some(rest) = line.strip_prefix(".route(\"") {
                path = rest.split('"').next().map(str::to_owned);
            } else if line.starts_with('"') && line.ends_with("\",") {
                path = Some(line.trim_matches(|c| c == '"' || c == ',').to_owned());
            }
            if !line.contains("::routes::") {
                continue;
            }
            for (needle, method) in [
                ("post(", "POST"),
                ("patch(", "PATCH"),
                ("put(", "PUT"),
                ("delete(", "DELETE"),
            ] {
                let is_handler = line.starts_with(needle) || line.contains(&format!(" {needle}"));
                if is_handler && let Some(path) = &path {
                    declared.push((method.to_owned(), path.clone()));
                }
            }
        }

        assert!(!declared.is_empty(), "no mutating routes were parsed");
        for (method, path) in declared {
            let known = AUTHENTICATED_MUTATING_ROUTES
                .iter()
                .chain(EXEMPT_MUTATING_ROUTES)
                .any(|(m, p)| *m == method && *p == path);
            assert!(
                known,
                "{method} {path} is not covered by the CSRF matrix tables"
            );
        }
    }
}
