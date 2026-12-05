//! Two-household regression tests for cross-household UUID / IDOR hardening.
//!
//! Requires a reachable PostgreSQL (`DATABASE_URL`); `#[sqlx::test]` creates an
//! isolated database per test and applies all migrations.

use std::sync::Arc;

use axum::{
    Router,
    body::Body,
    http::{Request, StatusCode},
};
use expenser_api::{
    AppState, app,
    auth::session::{generate_csrf_token, generate_token, hash_token},
    config::Config,
    rate_limit::RateLimiter,
};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use sqlx::PgPool;
use tower::ServiceExt;
use uuid::Uuid;

const ORIGIN: &str = "http://localhost:5173";

#[derive(Clone)]
struct Actor {
    id: Uuid,
    token: String,
}

struct World {
    router: Router,
    pool: PgPool,
    hh_a: Uuid,
    hh_b: Uuid,
    /// Household A: owner, household-visible account + private account.
    a1: Actor,
    /// Household A: plain member (must not see a1's private account).
    a2: Actor,
    /// Household B owner.
    b1: Actor,
    a_shared: Uuid,
    a_shared_2: Uuid,
    a_private: Uuid,
    b_shared: Uuid,
    a_cat: Uuid,
    b_cat: Uuid,
}

async fn insert_user(pool: &PgPool, email: &str) -> Actor {
    let id: Uuid = sqlx::query_scalar(
        r#"
        INSERT INTO users (email, password_hash, display_name, locale, timezone, currency)
        VALUES ($1, 'unused', 'Test', 'en-US', 'UTC', 'USD')
        RETURNING id
        "#,
    )
    .bind(email)
    .fetch_one(pool)
    .await
    .unwrap();

    let token = generate_token();
    sqlx::query(
        "INSERT INTO sessions (user_id, token_hash, expires_at) VALUES ($1, $2, now() + interval '1 day')",
    )
    .bind(id)
    .bind(hash_token(&token))
    .execute(pool)
    .await
    .unwrap();
    Actor { id, token }
}

async fn insert_household(pool: &PgPool, name: &str) -> Uuid {
    sqlx::query_scalar(
        "INSERT INTO households (name, base_currency) VALUES ($1, 'USD') RETURNING id",
    )
    .bind(name)
    .fetch_one(pool)
    .await
    .unwrap()
}

async fn add_member(pool: &PgPool, household: Uuid, user: Uuid, role: &str) {
    sqlx::query("INSERT INTO household_members (household_id, user_id, role) VALUES ($1, $2, $3)")
        .bind(household)
        .bind(user)
        .bind(role)
        .execute(pool)
        .await
        .unwrap();
}

async fn insert_account(
    pool: &PgPool,
    household: Uuid,
    owner: Uuid,
    visibility: &str,
    name: &str,
    opening: i64,
) -> Uuid {
    sqlx::query_scalar(
        r#"
        INSERT INTO accounts (household_id, owner_user_id, visibility, name, type, currency, opening_balance_minor)
        VALUES ($1, $2, $3, $4, 'checking', 'USD', $5)
        RETURNING id
        "#,
    )
    .bind(household)
    .bind(owner)
    .bind(visibility)
    .bind(name)
    .bind(opening)
    .fetch_one(pool)
    .await
    .unwrap()
}

async fn insert_category(pool: &PgPool, household: Uuid, name: &str) -> Uuid {
    sqlx::query_scalar(
        "INSERT INTO categories (household_id, name, kind) VALUES ($1, $2, 'expense') RETURNING id",
    )
    .bind(household)
    .bind(name)
    .fetch_one(pool)
    .await
    .unwrap()
}

async fn world(pool: PgPool) -> World {
    let hh_a = insert_household(&pool, "A").await;
    let hh_b = insert_household(&pool, "B").await;
    let a1 = insert_user(&pool, "a1@example.com").await;
    let a2 = insert_user(&pool, "a2@example.com").await;
    let b1 = insert_user(&pool, "b1@example.com").await;
    add_member(&pool, hh_a, a1.id, "owner").await;
    add_member(&pool, hh_a, a2.id, "member").await;
    add_member(&pool, hh_b, b1.id, "owner").await;

    let a_shared = insert_account(&pool, hh_a, a1.id, "household", "A shared", 0).await;
    let a_shared_2 = insert_account(&pool, hh_a, a1.id, "household", "A shared 2", 0).await;
    let a_private = insert_account(&pool, hh_a, a1.id, "private", "A private", 5_000).await;
    let b_shared = insert_account(&pool, hh_b, b1.id, "household", "B shared", 0).await;
    let a_cat = insert_category(&pool, hh_a, "A cat").await;
    let b_cat = insert_category(&pool, hh_b, "B cat").await;

    let state = AppState {
        db: pool.clone(),
        config: Arc::new(Config {
            bind_addr: "127.0.0.1:8081".parse().unwrap(),
            database_url: String::new(),
            app_origin: ORIGIN.to_owned(),
            cookie_secure: false,
            base_url: ORIGIN.to_owned(),
        }),
        rate_limiter: Arc::new(RateLimiter::new()),
        bank_key: Arc::new([7u8; 32]),
    };

    World {
        router: app(state),
        pool,
        hh_a,
        hh_b,
        a1,
        a2,
        b1,
        a_shared,
        a_shared_2,
        a_private,
        b_shared,
        a_cat,
        b_cat,
    }
}

async fn send(
    router: &Router,
    method: &str,
    uri: &str,
    actor: &Actor,
    content_type: Option<&str>,
    body: Body,
) -> (StatusCode, Value) {
    let csrf = generate_csrf_token();
    let mut builder = Request::builder()
        .method(method)
        .uri(uri)
        .header(
            "cookie",
            format!("expenser_session={}; expenser_csrf={csrf}", actor.token),
        )
        .header("x-csrf-token", csrf)
        .header("origin", ORIGIN);
    if let Some(ct) = content_type {
        builder = builder.header("content-type", ct);
    }
    let response = router
        .clone()
        .oneshot(builder.body(body).unwrap())
        .await
        .unwrap();
    let status = response.status();
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    let value = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
    (status, value)
}

async fn json_req(
    w: &World,
    method: &str,
    uri: &str,
    actor: &Actor,
    body: Option<Value>,
) -> (StatusCode, Value) {
    match body {
        Some(b) => {
            send(
                &w.router,
                method,
                uri,
                actor,
                Some("application/json"),
                Body::from(b.to_string()),
            )
            .await
        }
        None => send(&w.router, method, uri, actor, None, Body::empty()).await,
    }
}

fn multipart_preview(account_id: &str, profile_id: Option<&str>) -> (String, Body) {
    let boundary = "XBOUNDARYX";
    let mut body = String::new();
    let mut field = |name: &str, value: &str| {
        body.push_str(&format!(
            "--{boundary}\r\nContent-Disposition: form-data; name=\"{name}\"\r\n\r\n{value}\r\n"
        ));
    };
    field("account_id", account_id);
    if let Some(p) = profile_id {
        field("profile_id", p);
    }
    field("has_header", "false");
    field("column_map", r#"{"date":0,"amount":1,"payee":2}"#);
    body.push_str(&format!(
        "--{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"t.csv\"\r\nContent-Type: text/csv\r\n\r\n2026-12-01,-12.50,Coffee\r\n--{boundary}--\r\n"
    ));
    (
        format!("multipart/form-data; boundary={boundary}"),
        Body::from(body),
    )
}

async fn preview(
    w: &World,
    actor: &Actor,
    account: Uuid,
    profile: Option<&str>,
) -> (StatusCode, Value) {
    let (ct, body) = multipart_preview(&account.to_string(), profile);
    send(
        &w.router,
        "POST",
        "/api/imports/preview",
        actor,
        Some(&ct),
        body,
    )
    .await
}

async fn insert_tx(
    w: &World,
    hh: Uuid,
    account: Uuid,
    cat: Option<Uuid>,
    amount: i64,
    booked: &str,
) {
    sqlx::query(
        r#"
        INSERT INTO transactions (household_id, account_id, booked_at, amount_minor, currency, category_id)
        VALUES ($1, $2, $3::date, $4, 'USD', $5)
        "#,
    )
    .bind(hh)
    .bind(account)
    .bind(booked)
    .bind(amount)
    .bind(cat)
    .execute(&w.pool)
    .await
    .unwrap();
}

// ---------------------------------------------------------------------------
// Transactions
// ---------------------------------------------------------------------------

#[sqlx::test(migrator = "expenser_api::MIGRATOR")]
async fn transactions_reject_cross_household_and_hidden_refs(pool: PgPool) {
    let w = world(pool).await;
    let tx_body = |account: Uuid, cat: Option<Uuid>| {
        json!({
            "accountId": account, "bookedAt": "2026-12-01", "amountMinor": -500,
            "currency": "USD", "categoryId": cat,
        })
    };

    // Foreign account.
    let (s, _) = json_req(
        &w,
        "POST",
        "/api/transactions",
        &w.a1,
        Some(tx_body(w.b_shared, None)),
    )
    .await;
    assert_eq!(s, StatusCode::NOT_FOUND);
    // Foreign category on own account.
    let (s, _) = json_req(
        &w,
        "POST",
        "/api/transactions",
        &w.a1,
        Some(tx_body(w.a_shared, Some(w.b_cat))),
    )
    .await;
    assert_eq!(s, StatusCode::NOT_FOUND);
    // Another member's private account.
    let (s, _) = json_req(
        &w,
        "POST",
        "/api/transactions",
        &w.a2,
        Some(tx_body(w.a_private, None)),
    )
    .await;
    assert_eq!(s, StatusCode::NOT_FOUND);
    // Control: own account + own category.
    let (s, created) = json_req(
        &w,
        "POST",
        "/api/transactions",
        &w.a1,
        Some(tx_body(w.a_shared, Some(w.a_cat))),
    )
    .await;
    assert_eq!(s, StatusCode::CREATED, "{created}");
    let tx_id = created["id"].as_str().unwrap().to_owned();

    // Update to a foreign category.
    let uri = format!("/api/transactions/{tx_id}");
    let (s, _) = json_req(
        &w,
        "PATCH",
        &uri,
        &w.a1,
        Some(json!({ "categoryId": w.b_cat })),
    )
    .await;
    assert_eq!(s, StatusCode::NOT_FOUND);
    let (s, _) = json_req(
        &w,
        "PATCH",
        &uri,
        &w.a1,
        Some(json!({ "categoryId": w.a_cat })),
    )
    .await;
    assert_eq!(s, StatusCode::OK);

    // Transfers: foreign destination, hidden source.
    let transfer = |from: Uuid, to: Uuid| {
        json!({ "fromAccountId": from, "toAccountId": to, "bookedAt": "2026-12-01",
                "amountMinor": 100, "currency": "USD" })
    };
    let (s, _) = json_req(
        &w,
        "POST",
        "/api/transactions/transfer",
        &w.a1,
        Some(transfer(w.a_shared, w.b_shared)),
    )
    .await;
    assert_eq!(s, StatusCode::NOT_FOUND);
    let (s, _) = json_req(
        &w,
        "POST",
        "/api/transactions/transfer",
        &w.a2,
        Some(transfer(w.a_private, w.a_shared)),
    )
    .await;
    assert_eq!(s, StatusCode::NOT_FOUND);

    // Other household cannot read it.
    let (s, _) = json_req(&w, "GET", &uri, &w.b1, None).await;
    assert_eq!(s, StatusCode::NOT_FOUND);

    // Nothing leaked into household B.
    let leaked: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM transactions WHERE household_id = $1")
            .bind(w.hh_b)
            .fetch_one(&w.pool)
            .await
            .unwrap();
    assert_eq!(leaked, 0);
}

// ---------------------------------------------------------------------------
// Imports
// ---------------------------------------------------------------------------

#[sqlx::test(migrator = "expenser_api::MIGRATOR")]
async fn imports_reject_cross_household_and_hidden_refs(pool: PgPool) {
    let w = world(pool).await;

    // Foreign / hidden accounts.
    let (s, _) = preview(&w, &w.a1, w.b_shared, None).await;
    assert_eq!(s, StatusCode::NOT_FOUND);
    let (s, _) = preview(&w, &w.a2, w.a_private, None).await;
    assert_eq!(s, StatusCode::NOT_FOUND);

    // Foreign profile must be rejected, not silently ignored.
    let b_profile: Uuid = sqlx::query_scalar(
        "INSERT INTO import_profiles (household_id, name) VALUES ($1, 'B profile') RETURNING id",
    )
    .bind(w.hh_b)
    .fetch_one(&w.pool)
    .await
    .unwrap();
    let (s, _) = preview(&w, &w.a1, w.a_shared, Some(&b_profile.to_string())).await;
    assert_eq!(s, StatusCode::NOT_FOUND);

    // Control preview.
    let (s, prev) = preview(&w, &w.a1, w.a_shared, None).await;
    assert_eq!(s, StatusCode::OK, "{prev}");
    let batch_id = prev["batchId"].as_str().unwrap().to_owned();

    let row = |cat: Option<Uuid>| {
        json!({ "date": "2026-12-01", "amountMinor": -1250, "currency": "USD",
                "payee": "Coffee", "categoryId": cat })
    };
    let commit = |account: Uuid, cat: Option<Uuid>| json!({ "batchId": batch_id, "accountId": account, "rows": [row(cat)] });

    // Other household cannot commit our batch.
    let (s, _) = json_req(
        &w,
        "POST",
        "/api/imports/commit",
        &w.b1,
        Some(commit(w.b_shared, None)),
    )
    .await;
    assert_eq!(s, StatusCode::NOT_FOUND);
    // Cannot retarget the batch to a different account.
    let (s, _) = json_req(
        &w,
        "POST",
        "/api/imports/commit",
        &w.a1,
        Some(commit(w.a_shared_2, None)),
    )
    .await;
    assert_eq!(s, StatusCode::BAD_REQUEST);
    // Foreign category on a row.
    let (s, _) = json_req(
        &w,
        "POST",
        "/api/imports/commit",
        &w.a1,
        Some(commit(w.a_shared, Some(w.b_cat))),
    )
    .await;
    assert_eq!(s, StatusCode::NOT_FOUND);
    // Nothing was written by the rejected commits.
    let n: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM transactions")
        .fetch_one(&w.pool)
        .await
        .unwrap();
    assert_eq!(n, 0);
    // Control commit.
    let (s, done) = json_req(
        &w,
        "POST",
        "/api/imports/commit",
        &w.a1,
        Some(commit(w.a_shared, Some(w.a_cat))),
    )
    .await;
    assert_eq!(s, StatusCode::OK, "{done}");

    // Batch on a private account: invisible to another member and household.
    let (s, prev) = preview(&w, &w.a1, w.a_private, None).await;
    assert_eq!(s, StatusCode::OK, "{prev}");
    let private_batch = prev["batchId"].as_str().unwrap().to_owned();
    let (s, _) = json_req(
        &w,
        "POST",
        "/api/imports/commit",
        &w.a2,
        Some(json!({ "batchId": private_batch, "accountId": w.a_private, "rows": [] })),
    )
    .await;
    assert_eq!(s, StatusCode::NOT_FOUND);
    let (s, list) = json_req(&w, "GET", "/api/imports/batches", &w.a2, None).await;
    assert_eq!(s, StatusCode::OK);
    assert!(
        !list
            .as_array()
            .unwrap()
            .iter()
            .any(|b| b["id"] == private_batch.as_str()),
        "private-account batch leaked to another member"
    );
    let (s, list) = json_req(&w, "GET", "/api/imports/batches", &w.b1, None).await;
    assert_eq!(s, StatusCode::OK);
    assert!(list.as_array().unwrap().is_empty());
}

// ---------------------------------------------------------------------------
// Budgets
// ---------------------------------------------------------------------------

#[sqlx::test(migrator = "expenser_api::MIGRATOR")]
async fn budgets_reject_foreign_category_and_hide_private_spend(pool: PgPool) {
    let w = world(pool).await;
    let budget =
        |cat: Uuid| json!({ "categoryId": cat, "periodMonth": "2026-12-01", "limitMinor": 10_000 });

    let (s, _) = json_req(&w, "POST", "/api/budgets", &w.a1, Some(budget(w.b_cat))).await;
    assert_eq!(s, StatusCode::NOT_FOUND);
    let (s, _) = json_req(&w, "POST", "/api/budgets", &w.a1, Some(budget(w.a_cat))).await;
    assert_eq!(s, StatusCode::OK);

    // Spend on a1's private account counts for a1 only.
    insert_tx(&w, w.hh_a, w.a_private, Some(w.a_cat), -700, "2026-12-02").await;
    insert_tx(&w, w.hh_a, w.a_shared, Some(w.a_cat), -300, "2026-12-03").await;

    let uri = "/api/budgets?periodMonth=2026-12-01";
    let (_, owner_view) = json_req(&w, "GET", uri, &w.a1, None).await;
    assert_eq!(owner_view[0]["spentMinor"], 1000);
    let (_, member_view) = json_req(&w, "GET", uri, &w.a2, None).await;
    assert_eq!(member_view[0]["spentMinor"], 300);
    let (_, other_hh) = json_req(&w, "GET", uri, &w.b1, None).await;
    assert!(other_hh.as_array().unwrap().is_empty());
}

// ---------------------------------------------------------------------------
// Goals
// ---------------------------------------------------------------------------

#[sqlx::test(migrator = "expenser_api::MIGRATOR")]
async fn goals_reject_foreign_account_and_hide_private_balance(pool: PgPool) {
    let w = world(pool).await;
    let goal =
        |account: Uuid| json!({ "name": "Trip", "targetMinor": 100_000, "accountId": account });

    let (s, _) = json_req(&w, "POST", "/api/goals", &w.a1, Some(goal(w.b_shared))).await;
    assert_eq!(s, StatusCode::NOT_FOUND);
    let (s, _) = json_req(&w, "POST", "/api/goals", &w.a2, Some(goal(w.a_private))).await;
    assert_eq!(s, StatusCode::NOT_FOUND);

    let (s, created) = json_req(&w, "POST", "/api/goals", &w.a1, Some(goal(w.a_private))).await;
    assert_eq!(s, StatusCode::CREATED, "{created}");
    assert_eq!(created["currentMinor"], 5_000);
    let goal_id = created["id"].as_str().unwrap().to_owned();

    // The same (shared) goal must not reveal the private account to a2.
    let (_, list) = json_req(&w, "GET", "/api/goals", &w.a2, None).await;
    assert_eq!(list[0]["currentMinor"], 0);
    assert!(list[0]["accountId"].is_null());

    // Update paths.
    let uri = format!("/api/goals/{goal_id}");
    let (s, _) = json_req(
        &w,
        "PATCH",
        &uri,
        &w.a1,
        Some(json!({ "accountId": w.b_shared })),
    )
    .await;
    assert_eq!(s, StatusCode::NOT_FOUND);
    let (s, _) = json_req(
        &w,
        "PATCH",
        &uri,
        &w.a2,
        Some(json!({ "accountId": w.a_private })),
    )
    .await;
    assert_eq!(s, StatusCode::NOT_FOUND);
    let (s, _) = json_req(
        &w,
        "PATCH",
        &uri,
        &w.a2,
        Some(json!({ "accountId": w.a_shared })),
    )
    .await;
    assert_eq!(s, StatusCode::OK);
}

// ---------------------------------------------------------------------------
// Recurring
// ---------------------------------------------------------------------------

#[sqlx::test(migrator = "expenser_api::MIGRATOR")]
async fn recurring_reject_foreign_account_and_category(pool: PgPool) {
    let w = world(pool).await;
    let rule = |account: Option<Uuid>, cat: Option<Uuid>| {
        json!({ "name": "Rent", "amountMinor": -100_000, "currency": "USD",
                "frequency": "monthly", "nextDue": "2027-01-01",
                "accountId": account, "categoryId": cat })
    };

    let (s, _) = json_req(
        &w,
        "POST",
        "/api/recurring",
        &w.a1,
        Some(rule(Some(w.b_shared), None)),
    )
    .await;
    assert_eq!(s, StatusCode::NOT_FOUND);
    let (s, _) = json_req(
        &w,
        "POST",
        "/api/recurring",
        &w.a1,
        Some(rule(None, Some(w.b_cat))),
    )
    .await;
    assert_eq!(s, StatusCode::NOT_FOUND);
    let (s, _) = json_req(
        &w,
        "POST",
        "/api/recurring",
        &w.a2,
        Some(rule(Some(w.a_private), None)),
    )
    .await;
    assert_eq!(s, StatusCode::NOT_FOUND);
    let (s, body) = json_req(
        &w,
        "POST",
        "/api/recurring",
        &w.a1,
        Some(rule(Some(w.a_shared), Some(w.a_cat))),
    )
    .await;
    assert_eq!(s, StatusCode::CREATED, "{body}");

    let n: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM recurring_rules WHERE household_id = $1")
        .bind(w.hh_b)
        .fetch_one(&w.pool)
        .await
        .unwrap();
    assert_eq!(n, 0);
}

// ---------------------------------------------------------------------------
// Database constraints (defence in depth, independent of handlers)
// ---------------------------------------------------------------------------

fn assert_fk_violation(result: Result<sqlx::postgres::PgQueryResult, sqlx::Error>, what: &str) {
    let err = result.expect_err(what);
    let code = err
        .as_database_error()
        .and_then(|e| e.code().map(|c| c.into_owned()));
    assert_eq!(code.as_deref(), Some("23503"), "{what}: {err}");
}

#[sqlx::test(migrator = "expenser_api::MIGRATOR")]
async fn database_rejects_cross_household_references(pool: PgPool) {
    let w = world(pool).await;
    let p = &w.pool;

    assert_fk_violation(
        sqlx::query(
            "INSERT INTO transactions (household_id, account_id, booked_at, amount_minor, currency) VALUES ($1, $2, '2026-12-01', 1, 'USD')",
        )
        .bind(w.hh_a)
        .bind(w.b_shared)
        .execute(p)
        .await,
        "transaction -> foreign account",
    );
    assert_fk_violation(
        sqlx::query(
            "INSERT INTO transactions (household_id, account_id, booked_at, amount_minor, currency, category_id) VALUES ($1, $2, '2026-12-01', 1, 'USD', $3)",
        )
        .bind(w.hh_a)
        .bind(w.a_shared)
        .bind(w.b_cat)
        .execute(p)
        .await,
        "transaction -> foreign category",
    );
    assert_fk_violation(
        sqlx::query("INSERT INTO import_batches (household_id, account_id) VALUES ($1, $2)")
            .bind(w.hh_a)
            .bind(w.b_shared)
            .execute(p)
            .await,
        "import batch -> foreign account",
    );
    assert_fk_violation(
        sqlx::query(
            "INSERT INTO categorization_rules (household_id, pattern, category_id) VALUES ($1, 'x', $2)",
        )
        .bind(w.hh_a)
        .bind(w.b_cat)
        .execute(p)
        .await,
        "categorization rule -> foreign category",
    );
    assert_fk_violation(
        sqlx::query(
            "INSERT INTO budgets (household_id, category_id, period_month, limit_minor) VALUES ($1, $2, '2026-12-01', 1)",
        )
        .bind(w.hh_a)
        .bind(w.b_cat)
        .execute(p)
        .await,
        "budget -> foreign category",
    );
    assert_fk_violation(
        sqlx::query("INSERT INTO goals (household_id, name, target_minor, account_id) VALUES ($1, 'g', 1, $2)")
            .bind(w.hh_a)
            .bind(w.b_shared)
            .execute(p)
            .await,
        "goal -> foreign account",
    );
    assert_fk_violation(
        sqlx::query(
            "INSERT INTO recurring_rules (household_id, account_id, name, amount_minor, currency, next_due) VALUES ($1, $2, 'r', 1, 'USD', '2027-01-01')",
        )
        .bind(w.hh_a)
        .bind(w.b_shared)
        .execute(p)
        .await,
        "recurring rule -> foreign account",
    );
    assert_fk_violation(
        sqlx::query(
            "INSERT INTO recurring_rules (household_id, category_id, name, amount_minor, currency, next_due) VALUES ($1, $2, 'r', 1, 'USD', '2027-01-01')",
        )
        .bind(w.hh_a)
        .bind(w.b_cat)
        .execute(p)
        .await,
        "recurring rule -> foreign category",
    );
    assert_fk_violation(
        sqlx::query("UPDATE categories SET parent_id = $1 WHERE id = $2")
            .bind(w.b_cat)
            .bind(w.a_cat)
            .execute(p)
            .await,
        "category -> foreign parent",
    );

    // Same-household references still work, and deleting a category nulls only
    // the reference (household_id stays intact).
    insert_tx(&w, w.hh_a, w.a_shared, Some(w.a_cat), -1, "2026-12-01").await;
    sqlx::query("DELETE FROM categories WHERE id = $1")
        .bind(w.a_cat)
        .execute(p)
        .await
        .unwrap();
    let (cat, hh): (Option<Uuid>, Uuid) =
        sqlx::query_as("SELECT category_id, household_id FROM transactions LIMIT 1")
            .fetch_one(p)
            .await
            .unwrap();
    assert!(cat.is_none());
    assert_eq!(hh, w.hh_a);
}
