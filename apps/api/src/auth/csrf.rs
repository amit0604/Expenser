use axum::{
    extract::Request,
    http::HeaderMap,
    middleware::Next,
    response::{IntoResponse, Response},
};
use subtle::ConstantTimeEq;

use crate::{
    auth::{origin::is_mutating, session::CSRF_COOKIE},
    error::ApiError,
};

/// Header the SPA must echo from the `expenser_csrf` cookie (double submit).
pub const CSRF_HEADER: &str = "x-csrf-token";

/// Mutating routes that run before a session (and therefore a CSRF cookie)
/// exists. They stay protected by the strict `Origin` check instead.
const PRE_SESSION_EXEMPT: &[&str] = &[
    "/api/setup",
    "/api/auth/login",
    "/api/auth/signup",
    "/api/auth/verify-email",
    "/api/auth/forgot-password",
    "/api/auth/reset-password",
];

fn is_exempt(path: &str) -> bool {
    PRE_SESSION_EXEMPT.contains(&path)
}

/// Double-submit check: the `expenser_csrf` cookie and the `X-CSRF-Token`
/// header must both be present, non-empty and equal (constant-time compare).
pub fn verify_headers(headers: &HeaderMap) -> Result<(), ApiError> {
    let jar = axum_extra::extract::cookie::CookieJar::from_headers(headers);
    let cookie = jar
        .get(CSRF_COOKIE)
        .map(|cookie| cookie.value())
        .filter(|value| !value.is_empty())
        .ok_or_else(ApiError::csrf_invalid)?;

    let header = headers
        .get(CSRF_HEADER)
        .and_then(|value| value.to_str().ok())
        .filter(|value| !value.is_empty())
        .ok_or_else(ApiError::csrf_invalid)?;

    if cookie.as_bytes().ct_eq(header.as_bytes()).unwrap_u8() != 1 {
        return Err(ApiError::csrf_invalid());
    }

    Ok(())
}

/// Global CSRF enforcement for every mutating API request, except the
/// pre-session routes in [`PRE_SESSION_EXEMPT`]. Runs after the `Origin` check
/// and before routing to handlers, so new routes are protected by default.
pub async fn enforce_csrf(request: Request, next: Next) -> Response {
    if is_mutating(request.method())
        && !is_exempt(request.uri().path())
        && let Err(error) = verify_headers(request.headers())
    {
        return error.into_response();
    }

    next.run(request).await
}
