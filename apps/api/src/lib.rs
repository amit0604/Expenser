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
pub mod household_scope;
pub mod households;
pub mod imports;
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
    /// AES-256-GCM key for encrypting bank provider tokens.
    pub bank_key: Arc<[u8; 32]>,
}

impl AppState {
    pub fn new(db: PgPool, config: Config, bank_key: [u8; 32]) -> Self {
        Self {
            db,
            config: Arc::new(config),
            rate_limiter: Arc::new(RateLimiter::new()),
            bank_key: Arc::new(bank_key),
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
        .route("/api/auth/me", get(auth::routes::me))
        .route("/api/auth/logout", post(auth::routes::logout))
        .route("/api/auth/logout-all", post(auth::routes::logout_all))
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
        // Layers are applied from the inside out: origin checks are innermost
        // so every response still receives the security and cache headers.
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
    use crate::{config::Config, rate_limit::RateLimiter};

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
            }),
            rate_limiter: Arc::new(RateLimiter::new()),
            bank_key: Arc::new([0u8; 32]),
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
}
