use std::{
    collections::HashMap,
    net::IpAddr,
    sync::Mutex,
    time::{Duration, Instant},
};

/// Small in-memory fixed-window limiter, keyed by client IP address and bucket.
///
/// `tower-governor` is intentionally not used here: the current tower/Axum
/// versions make its extractor setup awkward with `Router::oneshot` tests and
/// `ConnectInfo`. This limiter is deliberately simple, has no background task,
/// and prunes expired windows on every check. One instance is shared by the
/// whole API process.
///
/// Client IP comes from `auth::ClientInfo`: the TCP peer by default, or the
/// rightmost trusted `X-Forwarded-For` hop when `TRUSTED_PROXY_CIDRS` matches.
#[derive(Debug, Default)]
pub struct RateLimiter {
    entries: Mutex<HashMap<(Bucket, IpAddr), Window>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Bucket {
    Login,
    Setup,
    Signup,
    PasswordReset,
    Totp,
    BankLink,
    BankConnect,
    SessionRevoke,
}

impl Bucket {
    fn limit(self) -> u32 {
        match self {
            Self::Login => 10,
            Self::Setup => 5,
            Self::Signup => 5,
            Self::PasswordReset => 5,
            Self::Totp => 10,
            Self::BankLink => 20,
            Self::BankConnect => 20,
            Self::SessionRevoke => 30,
        }
    }

    fn window(self) -> Duration {
        match self {
            Self::Login => Duration::from_secs(5 * 60),
            Self::Setup => Duration::from_secs(15 * 60),
            Self::Signup => Duration::from_secs(15 * 60),
            Self::PasswordReset => Duration::from_secs(15 * 60),
            Self::Totp => Duration::from_secs(5 * 60),
            Self::BankLink => Duration::from_secs(15 * 60),
            Self::BankConnect => Duration::from_secs(15 * 60),
            Self::SessionRevoke => Duration::from_secs(5 * 60),
        }
    }
}

#[derive(Debug)]
struct Window {
    count: u32,
    reset_at: Instant,
}

impl RateLimiter {
    pub fn new() -> Self {
        Self::default()
    }

    /// Count one attempt. Returns `Err(retry_after_seconds)` when the bucket is
    /// exhausted. Successful and failed attempts both count.
    pub fn check(&self, bucket: Bucket, ip: IpAddr) -> Result<(), u64> {
        let now = Instant::now();
        let mut entries = self
            .entries
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());

        // Keep the map bounded for long-running processes. The map is small
        // (family-scale), so a sweep per auth attempt is acceptable.
        entries.retain(|_, window| window.reset_at > now);

        let window = entries.entry((bucket, ip)).or_insert_with(|| Window {
            count: 0,
            reset_at: now + bucket.window(),
        });

        if window.count >= bucket.limit() {
            let remaining = window.reset_at.saturating_duration_since(now);
            return Err(remaining.as_secs().max(1));
        }

        window.count += 1;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn login_limit_is_ten_attempts() {
        let limiter = RateLimiter::new();
        let ip = IpAddr::from([127, 0, 0, 1]);

        for _ in 0..10 {
            assert!(limiter.check(Bucket::Login, ip).is_ok());
        }
        assert!(limiter.check(Bucket::Login, ip).is_err());
    }

    #[test]
    fn buckets_are_independent() {
        let limiter = RateLimiter::new();
        let ip = IpAddr::from([127, 0, 0, 1]);

        for _ in 0..5 {
            assert!(limiter.check(Bucket::Setup, ip).is_ok());
        }
        assert!(limiter.check(Bucket::Setup, ip).is_err());
        assert!(limiter.check(Bucket::Login, ip).is_ok());
    }
}
