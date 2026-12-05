//! Two-household IDOR / privacy regression tests.
//!
//! These tests exercise the real Axum router against a migrated PostgreSQL
//! database. Each test gets its own database via `#[sqlx::test]`.
//!
//! Run with:
//!   $env:DATABASE_URL = "postgres://expenser:expenser@127.0.0.1:5432/expenser"
//!   cargo test -p expenser-api --test household_idor

use std::sync::Arc;

use axum::{
    Router,
    body::Body,
    http::{Request, StatusCode, header},
};
use expenser_api::{AppState, app, config::Config, rate_limit::RateLimiter};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use sqlx::PgPool;
use tower::ServiceExt;
use uuid::Uuid;

const APP_ORIGIN: &str = "http://localhost:5173";
const TEST_CSRF_TOKEN: &str = "test-csrf-token";

/// Route `tracing` output to the test writer when `RUST_LOG` is set. Keeps
/// failing tests diagnosable without leaking anything into normal runs.
fn init_tracing() {
    static INIT: std::sync::Once = std::sync::Once::new();
    INIT.call_once(|| {
        let _ = tracing_subscriber::fmt()
            .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
            .with_test_writer()
            .try_init();
    });
}

fn test_state(pool: PgPool) -> AppState {
    init_tracing();
    AppState {
        db: pool,
        config: Arc::new(Config {
            bind_addr: "127.0.0.1:8081"
                .parse()
                .expect("test bind address should parse"),
            database_url: "postgres://unused-in-tests".to_owned(),
            app_origin: APP_ORIGIN.to_owned(),
            cookie_secure: false,
            base_url: "http://localhost:8081".to_owned(),
            environment: expenser_api::config::Environment::Development,
            trusted_proxy_cidrs: Vec::new(),
            bank_primary_country: "IL".to_owned(),
            enable_demo_bank_provider: true,
            salt_edge: None,
            enable_public_signup: true,
        }),
        rate_limiter: Arc::new(RateLimiter::new()),
        bank_keys: Arc::new(expenser_api::bank_sync::encryption::KeyRing::from_current(
            [9u8; 32],
        )),
        mailer: expenser_api::mail::Mailer::Log,
    }
}

async fn seed_user(pool: &PgPool, email: &str, display_name: &str) -> Uuid {
    sqlx::query_scalar(
        r#"
        INSERT INTO users (email, password_hash, display_name, locale, timezone, currency)
        VALUES ($1, 'unused-in-tests', $2, 'en-US', 'UTC', 'USD')
        RETURNING id
        "#,
    )
    .bind(email)
    .bind(display_name)
    .fetch_one(pool)
    .await
    .expect("seed user")
}

async fn seed_household(pool: &PgPool, name: &str, owner_user_id: Uuid) -> Uuid {
    let household_id: Uuid = sqlx::query_scalar(
        r#"
        INSERT INTO households (name, base_currency, country_code)
        VALUES ($1, 'USD', 'US')
        RETURNING id
        "#,
    )
    .bind(name)
    .fetch_one(pool)
    .await
    .expect("seed household");

    sqlx::query(
        r#"
        INSERT INTO household_members (household_id, user_id, role)
        VALUES ($1, $2, 'owner')
        "#,
    )
    .bind(household_id)
    .bind(owner_user_id)
    .execute(pool)
    .await
    .expect("seed owner membership");

    household_id
}

async fn add_member(pool: &PgPool, household_id: Uuid, user_id: Uuid) {
    sqlx::query(
        r#"
        INSERT INTO household_members (household_id, user_id, role)
        VALUES ($1, $2, 'member')
        "#,
    )
    .bind(household_id)
    .bind(user_id)
    .execute(pool)
    .await
    .expect("seed member membership");
}

async fn seed_account(
    pool: &PgPool,
    household_id: Uuid,
    owner_user_id: Uuid,
    visibility: &str,
    name: &str,
    opening_balance_minor: i64,
) -> Uuid {
    sqlx::query_scalar(
        r#"
        INSERT INTO accounts (
            household_id, owner_user_id, visibility, name, type, currency,
            opening_balance_minor
        )
        VALUES ($1, $2, $3, $4, 'checking', 'USD', $5)
        RETURNING id
        "#,
    )
    .bind(household_id)
    .bind(owner_user_id)
    .bind(visibility)
    .bind(name)
    .bind(opening_balance_minor)
    .fetch_one(pool)
    .await
    .expect("seed account")
}

async fn seed_category(pool: &PgPool, household_id: Uuid, name: &str) -> Uuid {
    sqlx::query_scalar(
        r#"
        INSERT INTO categories (household_id, name, kind)
        VALUES ($1, $2, 'expense')
        RETURNING id
        "#,
    )
    .bind(household_id)
    .bind(name)
    .fetch_one(pool)
    .await
    .expect("seed category")
}

async fn seed_session(pool: &PgPool, user_id: Uuid) -> String {
    let token = format!("test-session-{}", Uuid::new_v4());
    let token_hash = Sha256::digest(token.as_bytes()).to_vec();

    sqlx::query(
        r#"
        INSERT INTO sessions (user_id, token_hash, expires_at)
        VALUES ($1, $2, now() + interval '1 day')
        "#,
    )
    .bind(user_id)
    .bind(token_hash)
    .execute(pool)
    .await
    .expect("seed session");

    token
}

async fn send(
    router: &Router,
    method: &str,
    uri: &str,
    token: Option<&str>,
    body: Option<Value>,
) -> (StatusCode, Value) {
    let mut builder = Request::builder()
        .method(method)
        .uri(uri)
        .header(header::ACCEPT, "application/json")
        .header(header::ORIGIN, APP_ORIGIN);

    if let Some(token) = token {
        // Mutating requests must pass the global double-submit CSRF check:
        // matching `expenser_csrf` cookie + `X-CSRF-Token` header.
        let cookie = if matches!(method, "POST" | "PUT" | "PATCH" | "DELETE") {
            builder = builder.header("x-csrf-token", TEST_CSRF_TOKEN);
            format!("expenser_session={token}; expenser_csrf={TEST_CSRF_TOKEN}")
        } else {
            format!("expenser_session={token}")
        };
        builder = builder.header(header::COOKIE, cookie);
    }

    let request = if let Some(body) = body {
        builder
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(body.to_string()))
            .expect("request should build")
    } else {
        builder.body(Body::empty()).expect("request should build")
    };

    let response = router
        .clone()
        .oneshot(request)
        .await
        .expect("router should respond");
    let status = response.status();
    let bytes = response
        .into_body()
        .collect()
        .await
        .expect("body should collect")
        .to_bytes();
    let value = if bytes.is_empty() {
        Value::Null
    } else {
        serde_json::from_slice(&bytes).unwrap_or(Value::Null)
    };

    (status, value)
}

fn assert_error(value: &Value, expected_code: &str) {
    assert_eq!(
        value["error"]["code"], expected_code,
        "unexpected error payload: {value}"
    );
}

// ---------------------------------------------------------------------------
// CSRF (global double-submit enforcement)
// ---------------------------------------------------------------------------

/// Send a mutating request with explicit (possibly missing/wrong) CSRF parts.
async fn send_with_csrf(
    router: &Router,
    token: &str,
    csrf_cookie: Option<&str>,
    csrf_header: Option<&str>,
) -> (StatusCode, Value) {
    let mut cookie = format!("expenser_session={token}");
    if let Some(value) = csrf_cookie {
        cookie.push_str(&format!("; expenser_csrf={value}"));
    }
    let mut builder = Request::builder()
        .method("POST")
        .uri("/api/budgets")
        .header(header::ACCEPT, "application/json")
        .header(header::ORIGIN, APP_ORIGIN)
        .header(header::CONTENT_TYPE, "application/json")
        .header(header::COOKIE, cookie);
    if let Some(value) = csrf_header {
        builder = builder.header("x-csrf-token", value);
    }
    let request = builder
        .body(Body::from("{}"))
        .expect("request should build");

    let response = router
        .clone()
        .oneshot(request)
        .await
        .expect("router should respond");
    let status = response.status();
    let bytes = response
        .into_body()
        .collect()
        .await
        .expect("body should collect")
        .to_bytes();
    (
        status,
        serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    )
}

#[sqlx::test]
async fn mutating_request_without_matching_csrf_is_rejected(pool: PgPool) {
    let user = seed_user(&pool, "csrf@example.com", "Csrf User").await;
    let _household = seed_household(&pool, "Home", user).await;
    let token = seed_session(&pool, user).await;
    let router = app(test_state(pool.clone()));

    for (cookie, header) in [
        (None, None),
        (Some("abc"), None),
        (None, Some("abc")),
        (Some("abc"), Some("different")),
        (Some(""), Some("")),
    ] {
        let (status, body) = send_with_csrf(&router, &token, cookie, header).await;
        assert_eq!(status, StatusCode::FORBIDDEN, "body: {body}");
        assert_error(&body, "csrf_invalid");
    }
}

// ---------------------------------------------------------------------------
// Transactions
// ---------------------------------------------------------------------------

#[sqlx::test]
async fn transaction_with_foreign_category_is_rejected(pool: PgPool) {
    let attacker = seed_user(&pool, "attacker@example.com", "Attacker").await;
    let household = seed_household(&pool, "Attacker Home", attacker).await;
    let account = seed_account(&pool, household, attacker, "private", "Checking", 0).await;

    let victim = seed_user(&pool, "victim@example.com", "Victim").await;
    let victim_household = seed_household(&pool, "Victim Home", victim).await;
    let foreign_category = seed_category(&pool, victim_household, "Foreign").await;

    let token = seed_session(&pool, attacker).await;
    let router = app(test_state(pool.clone()));

    let (status, body) = send(
        &router,
        "POST",
        "/api/transactions",
        Some(&token),
        Some(json!({
            "accountId": account,
            "bookedAt": "2026-12-01",
            "amountMinor": -1_000,
            "currency": "USD",
            "categoryId": foreign_category,
        })),
    )
    .await;

    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_error(&body, "not_found");

    let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM transactions")
        .fetch_one(&pool)
        .await
        .expect("count transactions");
    assert_eq!(count, 0, "rejected request must not write a transaction");
}

#[sqlx::test]
async fn transaction_with_own_category_still_works(pool: PgPool) {
    let user = seed_user(&pool, "user@example.com", "User").await;
    let household = seed_household(&pool, "Home", user).await;
    let account = seed_account(&pool, household, user, "private", "Checking", 0).await;
    let category = seed_category(&pool, household, "Groceries").await;

    let token = seed_session(&pool, user).await;
    let router = app(test_state(pool.clone()));

    let (status, body) = send(
        &router,
        "POST",
        "/api/transactions",
        Some(&token),
        Some(json!({
            "accountId": account,
            "bookedAt": "2026-12-01",
            "amountMinor": -1_000,
            "currency": "USD",
            "categoryId": category,
        })),
    )
    .await;

    assert_eq!(status, StatusCode::CREATED, "body: {body}");
    assert_eq!(body["categoryId"], category.to_string());
}

// ---------------------------------------------------------------------------
// Budgets
// ---------------------------------------------------------------------------

#[sqlx::test]
async fn budget_with_foreign_category_is_rejected(pool: PgPool) {
    let user = seed_user(&pool, "budget@example.com", "Budget User").await;
    let _household = seed_household(&pool, "Home", user).await;

    let victim = seed_user(&pool, "budget-victim@example.com", "Victim").await;
    let victim_household = seed_household(&pool, "Victim Home", victim).await;
    let foreign_category = seed_category(&pool, victim_household, "Foreign").await;

    let token = seed_session(&pool, user).await;
    let router = app(test_state(pool.clone()));

    let (status, body) = send(
        &router,
        "POST",
        "/api/budgets",
        Some(&token),
        Some(json!({
            "categoryId": foreign_category,
            "periodMonth": "2026-12-01",
            "limitMinor": 50_000,
            "personal": false,
        })),
    )
    .await;

    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_error(&body, "not_found");

    let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM budgets")
        .fetch_one(&pool)
        .await
        .expect("count budgets");
    assert_eq!(count, 0);
}

// ---------------------------------------------------------------------------
// Goals
// ---------------------------------------------------------------------------

#[sqlx::test]
async fn goal_with_foreign_account_is_rejected(pool: PgPool) {
    let user = seed_user(&pool, "goal@example.com", "Goal User").await;
    let _household = seed_household(&pool, "Home", user).await;

    let victim = seed_user(&pool, "goal-victim@example.com", "Victim").await;
    let victim_household = seed_household(&pool, "Victim Home", victim).await;
    let foreign_account = seed_account(
        &pool,
        victim_household,
        victim,
        "private",
        "Foreign",
        900_000,
    )
    .await;

    let token = seed_session(&pool, user).await;
    let router = app(test_state(pool.clone()));

    let (status, body) = send(
        &router,
        "POST",
        "/api/goals",
        Some(&token),
        Some(json!({
            "name": "Holiday",
            "targetMinor": 100_000,
            "accountId": foreign_account,
            "personal": false,
        })),
    )
    .await;

    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_error(&body, "not_found");
}

#[sqlx::test]
async fn shared_goal_cannot_link_a_private_account(pool: PgPool) {
    let owner = seed_user(&pool, "owner@example.com", "Owner").await;
    let household = seed_household(&pool, "Home", owner).await;
    let private_account =
        seed_account(&pool, household, owner, "private", "Owner Private", 500_000).await;

    let member = seed_user(&pool, "member@example.com", "Member").await;
    add_member(&pool, household, member).await;

    let owner_token = seed_session(&pool, owner).await;
    let member_token = seed_session(&pool, member).await;
    let router = app(test_state(pool.clone()));

    // The owner cannot turn their own private balance into a shared goal.
    let (status, body) = send(
        &router,
        "POST",
        "/api/goals",
        Some(&owner_token),
        Some(json!({
            "name": "Shared holiday",
            "targetMinor": 100_000,
            "accountId": private_account,
            "personal": false,
        })),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_error(&body, "private_account");

    // Another member cannot even reference it.
    let (status, body) = send(
        &router,
        "POST",
        "/api/goals",
        Some(&member_token),
        Some(json!({
            "name": "Probe",
            "targetMinor": 100_000,
            "accountId": private_account,
            "personal": false,
        })),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_error(&body, "not_found");
}

#[sqlx::test]
async fn goal_progress_never_exposes_a_private_balance(pool: PgPool) {
    let owner = seed_user(&pool, "progress-owner@example.com", "Owner").await;
    let household = seed_household(&pool, "Home", owner).await;
    let private_account =
        seed_account(&pool, household, owner, "private", "Owner Private", 750_000).await;

    let member = seed_user(&pool, "progress-member@example.com", "Member").await;
    add_member(&pool, household, member).await;

    // Simulate a legacy row that predates the creation check: a shared goal
    // pointing at a private account. The read path must not leak the balance.
    sqlx::query(
        r#"
        INSERT INTO goals (household_id, owner_user_id, name, target_minor, account_id)
        VALUES ($1, NULL, 'Legacy shared goal', 100_000, $2)
        "#,
    )
    .bind(household)
    .bind(private_account)
    .execute(&pool)
    .await
    .expect("seed legacy goal");

    let member_token = seed_session(&pool, member).await;
    let router = app(test_state(pool.clone()));

    let (status, body) = send(&router, "GET", "/api/goals", Some(&member_token), None).await;
    assert_eq!(status, StatusCode::OK, "body: {body}");

    let goals = body.as_array().expect("goals array");
    assert_eq!(goals.len(), 1);
    assert_eq!(
        goals[0]["currentMinor"], 0,
        "private balance leaked through shared goal: {body}"
    );
}

// ---------------------------------------------------------------------------
// Recurring rules
// ---------------------------------------------------------------------------

#[sqlx::test]
async fn recurring_rule_with_foreign_references_is_rejected(pool: PgPool) {
    let user = seed_user(&pool, "recurring@example.com", "Recurring User").await;
    let _household = seed_household(&pool, "Home", user).await;

    let victim = seed_user(&pool, "recurring-victim@example.com", "Victim").await;
    let victim_household = seed_household(&pool, "Victim Home", victim).await;
    let foreign_account =
        seed_account(&pool, victim_household, victim, "household", "Foreign", 0).await;
    let foreign_category = seed_category(&pool, victim_household, "Foreign").await;

    let token = seed_session(&pool, user).await;
    let router = app(test_state(pool.clone()));

    let (status, body) = send(
        &router,
        "POST",
        "/api/recurring",
        Some(&token),
        Some(json!({
            "name": "Rent",
            "amountMinor": -120_000,
            "currency": "USD",
            "frequency": "monthly",
            "nextDue": "2026-12-01",
            "accountId": foreign_account,
            "personal": false,
        })),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_error(&body, "not_found");

    let (status, body) = send(
        &router,
        "POST",
        "/api/recurring",
        Some(&token),
        Some(json!({
            "name": "Rent",
            "amountMinor": -120_000,
            "currency": "USD",
            "frequency": "monthly",
            "nextDue": "2026-12-01",
            "categoryId": foreign_category,
            "personal": false,
        })),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_error(&body, "not_found");
}

// ---------------------------------------------------------------------------
// Imports
// ---------------------------------------------------------------------------

#[sqlx::test]
async fn import_commit_with_foreign_category_is_rejected(pool: PgPool) {
    let user = seed_user(&pool, "import@example.com", "Import User").await;
    let household = seed_household(&pool, "Home", user).await;
    let account = seed_account(&pool, household, user, "private", "Checking", 0).await;

    let victim = seed_user(&pool, "import-victim@example.com", "Victim").await;
    let victim_household = seed_household(&pool, "Victim Home", victim).await;
    let foreign_category = seed_category(&pool, victim_household, "Foreign").await;

    let batch: Uuid = sqlx::query_scalar(
        r#"
        INSERT INTO import_batches (household_id, account_id, status, created_by)
        VALUES ($1, $2, 'previewing', $3)
        RETURNING id
        "#,
    )
    .bind(household)
    .bind(account)
    .bind(user)
    .fetch_one(&pool)
    .await
    .expect("seed batch");

    let token = seed_session(&pool, user).await;
    let router = app(test_state(pool.clone()));

    let (status, body) = send(
        &router,
        "POST",
        "/api/imports/commit",
        Some(&token),
        Some(json!({
            "batchId": batch,
            "accountId": account,
            "rows": [{
                "date": "2026-12-01",
                "amountMinor": -1_000,
                "currency": "USD",
                "categoryId": foreign_category,
                "dedupeHash": "test-hash",
            }],
        })),
    )
    .await;

    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_error(&body, "not_found");

    let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM transactions")
        .fetch_one(&pool)
        .await
        .expect("count transactions");
    assert_eq!(count, 0);
}

// ---------------------------------------------------------------------------
// Defense in depth: the database itself rejects mismatched households
// ---------------------------------------------------------------------------

#[sqlx::test]
async fn database_rejects_cross_household_references(pool: PgPool) {
    let user = seed_user(&pool, "db@example.com", "DB User").await;
    let household = seed_household(&pool, "Home", user).await;
    let account = seed_account(&pool, household, user, "private", "Checking", 0).await;

    let victim = seed_user(&pool, "db-victim@example.com", "Victim").await;
    let victim_household = seed_household(&pool, "Victim Home", victim).await;
    let foreign_category = seed_category(&pool, victim_household, "Foreign").await;
    let foreign_account =
        seed_account(&pool, victim_household, victim, "household", "Foreign", 0).await;

    let transaction = sqlx::query(
        r#"
        INSERT INTO transactions (
            household_id, account_id, booked_at, amount_minor, currency, category_id
        )
        VALUES ($1, $2, '2026-12-01', -1_000, 'USD', $3)
        "#,
    )
    .bind(household)
    .bind(account)
    .bind(foreign_category)
    .execute(&pool)
    .await;
    assert!(
        transaction.is_err(),
        "cross-household transaction category must violate a FK"
    );

    let goal = sqlx::query(
        r#"
        INSERT INTO goals (household_id, name, target_minor, account_id)
        VALUES ($1, 'Cross household', 100_000, $2)
        "#,
    )
    .bind(household)
    .bind(foreign_account)
    .execute(&pool)
    .await;
    assert!(
        goal.is_err(),
        "cross-household goal account must violate a FK"
    );

    let budget = sqlx::query(
        r#"
        INSERT INTO budgets (household_id, category_id, period_month, limit_minor)
        VALUES ($1, $2, '2026-12-01', 50_000)
        "#,
    )
    .bind(household)
    .bind(foreign_category)
    .execute(&pool)
    .await;
    assert!(
        budget.is_err(),
        "cross-household budget category must violate a FK"
    );
}

// ---------------------------------------------------------------------------
// Privacy of budget aggregates
// ---------------------------------------------------------------------------

#[sqlx::test]
async fn update_transaction_with_foreign_category_is_rejected(pool: PgPool) {
    let user = seed_user(&pool, "update@example.com", "Update User").await;
    let household = seed_household(&pool, "Home", user).await;
    let account = seed_account(&pool, household, user, "private", "Checking", 0).await;
    let own_category = seed_category(&pool, household, "Groceries").await;

    let transaction: Uuid = sqlx::query_scalar(
        r#"
        INSERT INTO transactions (
            household_id, account_id, booked_at, amount_minor, currency, category_id
        )
        VALUES ($1, $2, '2026-12-01', -1_000, 'USD', $3)
        RETURNING id
        "#,
    )
    .bind(household)
    .bind(account)
    .bind(own_category)
    .fetch_one(&pool)
    .await
    .expect("seed transaction");

    let victim = seed_user(&pool, "update-victim@example.com", "Victim").await;
    let victim_household = seed_household(&pool, "Victim Home", victim).await;
    let foreign_category = seed_category(&pool, victim_household, "Foreign").await;

    let token = seed_session(&pool, user).await;
    let router = app(test_state(pool.clone()));

    let (status, body) = send(
        &router,
        "PATCH",
        &format!("/api/transactions/{transaction}"),
        Some(&token),
        Some(json!({ "categoryId": foreign_category })),
    )
    .await;

    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_error(&body, "not_found");

    let stored: Option<Uuid> =
        sqlx::query_scalar("SELECT category_id FROM transactions WHERE id = $1")
            .bind(transaction)
            .fetch_one(&pool)
            .await
            .expect("read transaction");
    assert_eq!(stored, Some(own_category), "foreign category was persisted");
}

#[sqlx::test]
async fn shared_recurring_rule_cannot_link_a_private_account(pool: PgPool) {
    let owner = seed_user(&pool, "rule-owner@example.com", "Owner").await;
    let household = seed_household(&pool, "Home", owner).await;
    let private_account =
        seed_account(&pool, household, owner, "private", "Owner Private", 0).await;

    let member = seed_user(&pool, "rule-member@example.com", "Member").await;
    add_member(&pool, household, member).await;

    let owner_token = seed_session(&pool, owner).await;
    let member_token = seed_session(&pool, member).await;
    let router = app(test_state(pool.clone()));

    let rule = json!({
        "name": "Private subscription",
        "amountMinor": -1_000,
        "currency": "USD",
        "frequency": "monthly",
        "nextDue": "2026-12-01",
        "accountId": private_account,
        "personal": false,
    });

    let (status, body) = send(
        &router,
        "POST",
        "/api/recurring",
        Some(&owner_token),
        Some(rule.clone()),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_error(&body, "private_account");

    let (status, body) = send(
        &router,
        "POST",
        "/api/recurring",
        Some(&member_token),
        Some(rule),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_error(&body, "not_found");
}

#[sqlx::test]
async fn import_commit_is_bound_to_its_batch_and_creator(pool: PgPool) {
    let owner = seed_user(&pool, "batch-owner@example.com", "Owner").await;
    let household = seed_household(&pool, "Home", owner).await;
    let account_a = seed_account(&pool, household, owner, "household", "A", 0).await;
    let account_b = seed_account(&pool, household, owner, "household", "B", 0).await;

    // Plain members cannot manage imports at all (403 from the role policy), so
    // promote this user to admin to exercise the creator-binding check (404).
    let member = seed_user(&pool, "batch-member@example.com", "Member").await;
    add_member(&pool, household, member).await;
    sqlx::query(
        "UPDATE household_members SET role = 'admin' WHERE household_id = $1 AND user_id = $2",
    )
    .bind(household)
    .bind(member)
    .execute(&pool)
    .await
    .expect("promote member to admin");

    let batch: Uuid = sqlx::query_scalar(
        r#"
        INSERT INTO import_batches (household_id, account_id, status, created_by)
        VALUES ($1, $2, 'previewing', $3)
        RETURNING id
        "#,
    )
    .bind(household)
    .bind(account_a)
    .bind(owner)
    .fetch_one(&pool)
    .await
    .expect("seed batch");

    let owner_token = seed_session(&pool, owner).await;
    let member_token = seed_session(&pool, member).await;
    let router = app(test_state(pool.clone()));

    let rows = json!([{
        "date": "2026-12-01",
        "amountMinor": -1_000,
        "currency": "USD",
        "dedupeHash": "bound-hash",
    }]);

    // Committing into a different account than the preview is rejected.
    let (status, body) = send(
        &router,
        "POST",
        "/api/imports/commit",
        Some(&owner_token),
        Some(json!({ "batchId": batch, "accountId": account_b, "rows": rows.clone() })),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_error(&body, "batch_account_mismatch");

    // Another admin cannot commit someone else's preview (creator binding).
    let (status, body) = send(
        &router,
        "POST",
        "/api/imports/commit",
        Some(&member_token),
        Some(json!({ "batchId": batch, "accountId": account_a, "rows": rows })),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_error(&body, "not_found");

    let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM transactions")
        .fetch_one(&pool)
        .await
        .expect("count transactions");
    assert_eq!(count, 0, "rejected commits must not write transactions");
}

#[sqlx::test]
async fn shared_budget_spend_excludes_private_accounts(pool: PgPool) {
    let owner = seed_user(&pool, "spend-owner@example.com", "Owner").await;
    let household = seed_household(&pool, "Home", owner).await;
    let private_account =
        seed_account(&pool, household, owner, "private", "Owner Private", 0).await;

    let member = seed_user(&pool, "spend-member@example.com", "Member").await;
    add_member(&pool, household, member).await;

    let category = seed_category(&pool, household, "Groceries").await;
    sqlx::query(
        r#"
        INSERT INTO budgets (household_id, owner_user_id, category_id, period_month, limit_minor)
        VALUES ($1, NULL, $2, '2026-12-01', 100_000)
        "#,
    )
    .bind(household)
    .bind(category)
    .execute(&pool)
    .await
    .expect("seed shared budget");

    sqlx::query(
        r#"
        INSERT INTO transactions (household_id, account_id, booked_at, amount_minor, currency, category_id)
        VALUES ($1, $2, '2026-12-05', -50_000, 'USD', $3)
        "#,
    )
    .bind(household)
    .bind(private_account)
    .bind(category)
    .execute(&pool)
    .await
    .expect("seed private spending");

    let member_token = seed_session(&pool, member).await;
    let router = app(test_state(pool.clone()));

    let (status, body) = send(
        &router,
        "GET",
        "/api/budgets?periodMonth=2026-12-01",
        Some(&member_token),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "body: {body}");
    assert_eq!(
        body[0]["spentMinor"], 0,
        "private spending leaked into a shared budget: {body}"
    );

    // A household-visible account does contribute to the shared budget.
    let shared_account = seed_account(&pool, household, owner, "household", "Joint", 0).await;
    sqlx::query(
        r#"
        INSERT INTO transactions (household_id, account_id, booked_at, amount_minor, currency, category_id)
        VALUES ($1, $2, '2026-12-06', -30_000, 'USD', $3)
        "#,
    )
    .bind(household)
    .bind(shared_account)
    .bind(category)
    .execute(&pool)
    .await
    .expect("seed shared spending");

    let (status, body) = send(
        &router,
        "GET",
        "/api/budgets?periodMonth=2026-12-01",
        Some(&member_token),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "body: {body}");
    assert_eq!(body[0]["spentMinor"], 30_000, "body: {body}");
}
