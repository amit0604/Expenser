//! OAuth `state` binding for the bank-link flow.
//!
//! A state value is:
//! - generated from 32 bytes of OS randomness (URL-safe base64, 43 chars),
//! - stored only as a SHA-256 hash (a database read never yields a usable value),
//! - bound to the initiating session, user, household and provider,
//! - valid for a short window (`STATE_TTL_SECONDS`), and
//! - consumable exactly once via a single atomic `UPDATE ... RETURNING`.
//!
//! `consume` deliberately returns a plain `bool`: callers cannot (and must not)
//! tell a client *why* a state was rejected, so mismatch, expiry, replay and
//! "never issued" are indistinguishable. State values are never logged.

use sqlx::PgPool;
use uuid::Uuid;

use crate::auth::session::{generate_token, hash_token};

/// Lifetime of an issued state. Long enough for a bank consent screen, short
/// enough that a leaked value is quickly useless.
pub const STATE_TTL_SECONDS: i64 = 600;

/// Maximum number of unconsumed, unexpired states one session may hold. Older
/// ones are discarded when a new state is issued so the table stays bounded.
pub const MAX_PENDING_PER_SESSION: i64 = 10;

/// The context a state is bound to. Both `issue` and `consume` must be given
/// the *same* values, taken from the authenticated session — never from the
/// request body.
#[derive(Debug, Clone, Copy)]
pub struct StateBinding<'a> {
    pub session_id: Uuid,
    pub user_id: Uuid,
    pub household_id: Uuid,
    pub provider: &'a str,
}

/// Generate a fresh, unguessable state value.
pub fn generate_state() -> String {
    generate_token()
}

/// Issue a new state for `binding` using the default lifetime.
pub async fn issue(db: &PgPool, binding: StateBinding<'_>) -> Result<String, sqlx::Error> {
    issue_with_ttl(db, binding, STATE_TTL_SECONDS).await
}

/// Issue a new state that expires after `ttl_seconds` (must be positive).
pub async fn issue_with_ttl(
    db: &PgPool,
    binding: StateBinding<'_>,
    ttl_seconds: i64,
) -> Result<String, sqlx::Error> {
    // Opportunistic cleanup: drop expired rows, then cap per-session backlog.
    sqlx::query("DELETE FROM bank_oauth_states WHERE expires_at <= now()")
        .execute(db)
        .await?;
    sqlx::query(
        r#"
        DELETE FROM bank_oauth_states
        WHERE id IN (
            SELECT id FROM bank_oauth_states
            WHERE session_id = $1 AND consumed_at IS NULL
            ORDER BY created_at DESC, id DESC
            OFFSET $2
        )
        "#,
    )
    .bind(binding.session_id)
    .bind(MAX_PENDING_PER_SESSION - 1)
    .execute(db)
    .await?;

    let state = generate_state();
    sqlx::query(
        r#"
        INSERT INTO bank_oauth_states
            (state_hash, session_id, user_id, household_id, provider, expires_at)
        VALUES ($1, $2, $3, $4, $5, now() + make_interval(secs => $6))
        "#,
    )
    .bind(hash_token(&state))
    .bind(binding.session_id)
    .bind(binding.user_id)
    .bind(binding.household_id)
    .bind(binding.provider)
    .bind(ttl_seconds as f64)
    .execute(db)
    .await?;

    Ok(state)
}

/// Atomically consume `state` for `binding`.
///
/// Returns `Ok(true)` only if the state exists, matches every bound field, has
/// not expired and has not been consumed before. The check and the
/// `consumed_at` write happen in one statement, so concurrent callers racing on
/// the same state see exactly one winner.
///
/// A rejected attempt (wrong session/user/household/provider) does *not*
/// consume the state, so a third party presenting a leaked value cannot burn
/// the legitimate user's pending flow.
pub async fn consume(
    db: &PgPool,
    binding: StateBinding<'_>,
    state: &str,
) -> Result<bool, sqlx::Error> {
    let consumed: Option<Uuid> = sqlx::query_scalar(
        r#"
        UPDATE bank_oauth_states
        SET consumed_at = now()
        WHERE state_hash = $1
          AND consumed_at IS NULL
          AND expires_at > now()
          AND session_id = $2
          AND user_id = $3
          AND household_id = $4
          AND provider = $5
        RETURNING id
        "#,
    )
    .bind(hash_token(state))
    .bind(binding.session_id)
    .bind(binding.user_id)
    .bind(binding.household_id)
    .bind(binding.provider)
    .fetch_optional(db)
    .await?;

    Ok(consumed.is_some())
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use sqlx::PgPool;

    use super::*;

    #[test]
    fn generated_states_are_long_unique_and_url_safe() {
        let mut seen = HashSet::new();
        for _ in 0..256 {
            let state = generate_state();
            assert_eq!(state.len(), 43, "32 bytes of base64url without padding");
            assert!(
                state
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
            );
            assert!(seen.insert(state), "states must not repeat");
        }
    }

    struct Fixture {
        session_id: Uuid,
        user_id: Uuid,
        household_id: Uuid,
    }

    impl Fixture {
        fn binding(&self) -> StateBinding<'static> {
            StateBinding {
                session_id: self.session_id,
                user_id: self.user_id,
                household_id: self.household_id,
                provider: "stub",
            }
        }
    }

    async fn insert_user_with_household_and_session(db: &PgPool, email: &str) -> Fixture {
        let user_id: Uuid = sqlx::query_scalar(
            r#"
            INSERT INTO users (email, password_hash, display_name, locale, timezone, currency)
            VALUES ($1, 'x', 'Test', 'en', 'UTC', 'USD')
            RETURNING id
            "#,
        )
        .bind(email)
        .fetch_one(db)
        .await
        .expect("user should insert");

        let household_id: Uuid = sqlx::query_scalar(
            "INSERT INTO households (name, base_currency) VALUES ('Home', 'USD') RETURNING id",
        )
        .fetch_one(db)
        .await
        .expect("household should insert");

        sqlx::query(
            "INSERT INTO household_members (household_id, user_id, role) VALUES ($1, $2, 'owner')",
        )
        .bind(household_id)
        .bind(user_id)
        .execute(db)
        .await
        .expect("membership should insert");

        let session_id = new_session(db, user_id).await;

        Fixture {
            session_id,
            user_id,
            household_id,
        }
    }

    async fn new_session(db: &PgPool, user_id: Uuid) -> Uuid {
        sqlx::query_scalar(
            r#"
            INSERT INTO sessions (user_id, token_hash, expires_at)
            VALUES ($1, $2, now() + interval '30 days')
            RETURNING id
            "#,
        )
        .bind(user_id)
        .bind(hash_token(&generate_token()))
        .fetch_one(db)
        .await
        .expect("session should insert")
    }

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn matching_state_consumes_once(db: PgPool) {
        let f = insert_user_with_household_and_session(&db, "a@example.com").await;
        let state = issue(&db, f.binding()).await.unwrap();

        assert!(consume(&db, f.binding(), &state).await.unwrap());
    }

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn state_is_stored_hashed_not_plaintext(db: PgPool) {
        let f = insert_user_with_household_and_session(&db, "a@example.com").await;
        let state = issue(&db, f.binding()).await.unwrap();

        let stored: Vec<u8> = sqlx::query_scalar("SELECT state_hash FROM bank_oauth_states")
            .fetch_one(&db)
            .await
            .unwrap();
        assert_eq!(stored, hash_token(&state));
        assert_ne!(stored, state.as_bytes());
    }

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn unknown_state_is_rejected(db: PgPool) {
        let f = insert_user_with_household_and_session(&db, "a@example.com").await;
        issue(&db, f.binding()).await.unwrap();

        assert!(!consume(&db, f.binding(), &generate_state()).await.unwrap());
    }

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn mismatched_session_user_household_or_provider_is_rejected(db: PgPool) {
        let f = insert_user_with_household_and_session(&db, "a@example.com").await;
        let other = insert_user_with_household_and_session(&db, "b@example.com").await;
        let second_session = new_session(&db, f.user_id).await;
        let state = issue(&db, f.binding()).await.unwrap();

        // Same user, different session.
        let wrong_session = StateBinding {
            session_id: second_session,
            ..f.binding()
        };
        assert!(!consume(&db, wrong_session, &state).await.unwrap());

        // Different user (and their own session / household).
        assert!(!consume(&db, other.binding(), &state).await.unwrap());

        // Right session, wrong user.
        let wrong_user = StateBinding {
            user_id: other.user_id,
            ..f.binding()
        };
        assert!(!consume(&db, wrong_user, &state).await.unwrap());

        // Right session and user, wrong household.
        let wrong_household = StateBinding {
            household_id: other.household_id,
            ..f.binding()
        };
        assert!(!consume(&db, wrong_household, &state).await.unwrap());

        // Wrong provider.
        let wrong_provider = StateBinding {
            provider: "plaid",
            ..f.binding()
        };
        assert!(!consume(&db, wrong_provider, &state).await.unwrap());

        // None of the failed attempts burned the state.
        assert!(consume(&db, f.binding(), &state).await.unwrap());
    }

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn expired_state_is_rejected(db: PgPool) {
        let f = insert_user_with_household_and_session(&db, "a@example.com").await;
        let state = issue(&db, f.binding()).await.unwrap();

        sqlx::query(
            r#"
            UPDATE bank_oauth_states
            SET created_at = now() - interval '2 hours',
                expires_at = now() - interval '1 hour'
            "#,
        )
        .execute(&db)
        .await
        .unwrap();

        assert!(!consume(&db, f.binding(), &state).await.unwrap());
    }

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn state_expires_after_ttl(db: PgPool) {
        let f = insert_user_with_household_and_session(&db, "a@example.com").await;
        let state = issue_with_ttl(&db, f.binding(), 1).await.unwrap();

        tokio::time::sleep(std::time::Duration::from_millis(1_300)).await;

        assert!(!consume(&db, f.binding(), &state).await.unwrap());
    }

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn replayed_state_is_rejected(db: PgPool) {
        let f = insert_user_with_household_and_session(&db, "a@example.com").await;
        let state = issue(&db, f.binding()).await.unwrap();

        assert!(consume(&db, f.binding(), &state).await.unwrap());
        assert!(!consume(&db, f.binding(), &state).await.unwrap());
        assert!(!consume(&db, f.binding(), &state).await.unwrap());
    }

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn concurrent_consume_has_exactly_one_winner(db: PgPool) {
        let f = insert_user_with_household_and_session(&db, "a@example.com").await;
        let state = issue(&db, f.binding()).await.unwrap();

        let mut tasks = Vec::new();
        for _ in 0..16 {
            let db = db.clone();
            let state = state.clone();
            let binding = f.binding();
            tasks.push(tokio::spawn(async move {
                consume(&db, binding, &state).await.unwrap()
            }));
        }

        let mut winners = 0;
        for task in tasks {
            if task.await.unwrap() {
                winners += 1;
            }
        }
        assert_eq!(winners, 1, "exactly one concurrent consumer may win");
    }

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn issuing_caps_pending_states_per_session(db: PgPool) {
        let f = insert_user_with_household_and_session(&db, "a@example.com").await;

        let first = issue(&db, f.binding()).await.unwrap();
        for _ in 0..MAX_PENDING_PER_SESSION {
            issue(&db, f.binding()).await.unwrap();
        }

        let pending: i64 =
            sqlx::query_scalar("SELECT count(*) FROM bank_oauth_states WHERE consumed_at IS NULL")
                .fetch_one(&db)
                .await
                .unwrap();
        assert_eq!(pending, MAX_PENDING_PER_SESSION);
        assert!(
            !consume(&db, f.binding(), &first).await.unwrap(),
            "oldest state is evicted once the cap is exceeded"
        );
    }

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn deleting_session_discards_its_states(db: PgPool) {
        let f = insert_user_with_household_and_session(&db, "a@example.com").await;
        let state = issue(&db, f.binding()).await.unwrap();

        sqlx::query("DELETE FROM sessions WHERE id = $1")
            .bind(f.session_id)
            .execute(&db)
            .await
            .unwrap();

        assert!(!consume(&db, f.binding(), &state).await.unwrap());
    }
}
