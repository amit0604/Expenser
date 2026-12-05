use std::net::{IpAddr, Ipv4Addr, SocketAddr};

use axum::{
    extract::{ConnectInfo, FromRequestParts},
    http::{header::USER_AGENT, request::Parts},
};

use crate::AppState;

/// Peer connection details used for session records, audit metadata, and rate
/// limiting. M1 deliberately uses the TCP peer address, not `X-Forwarded-For`;
/// trusted proxy handling is deferred to M7 deployment work.
#[derive(Debug, Clone)]
pub struct ClientInfo {
    pub ip: IpAddr,
    pub user_agent: Option<String>,
}

impl FromRequestParts<AppState> for ClientInfo {
    type Rejection = std::convert::Infallible;

    async fn from_request_parts(
        parts: &mut Parts,
        _state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let ip = parts
            .extensions
            .get::<ConnectInfo<SocketAddr>>()
            .map(|connect_info| connect_info.0.ip())
            .unwrap_or(IpAddr::V4(Ipv4Addr::LOCALHOST));

        let user_agent = parts
            .headers
            .get(USER_AGENT)
            .and_then(|value| value.to_str().ok())
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(|value| value.chars().take(512).collect());

        Ok(Self { ip, user_agent })
    }
}

impl ClientInfo {
    pub fn audit_metadata(&self) -> serde_json::Value {
        serde_json::json!({
            "ip": self.ip.to_string(),
            "userAgent": self.user_agent,
        })
    }
}
