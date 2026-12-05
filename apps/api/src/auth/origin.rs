use axum::{
    extract::{Request, State},
    http::Method,
    middleware::Next,
    response::{IntoResponse, Response},
};

use crate::{AppState, error::ApiError};

/// Methods that change state and therefore require origin and CSRF checks.
pub fn is_mutating(method: &Method) -> bool {
    matches!(
        *method,
        Method::POST | Method::PATCH | Method::PUT | Method::DELETE
    )
}

/// Reject every mutating API request whose `Origin` is missing or does not
/// exactly match `APP_ORIGIN`. This applies to setup and login too, so a
/// cross-site form cannot reach any state-changing handler.
pub async fn enforce_origin(
    State(state): State<AppState>,
    request: Request,
    next: Next,
) -> Response {
    if is_mutating(request.method()) {
        let origin = request
            .headers()
            .get(axum::http::header::ORIGIN)
            .and_then(|value| value.to_str().ok());

        if origin != Some(state.config.app_origin.as_str()) {
            return ApiError::invalid_origin().into_response();
        }
    }

    next.run(request).await
}
