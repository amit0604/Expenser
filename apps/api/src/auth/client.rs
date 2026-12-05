use std::net::{IpAddr, Ipv4Addr, SocketAddr};

use axum::{
    extract::{ConnectInfo, FromRequestParts},
    http::{header::USER_AGENT, request::Parts},
};

use crate::{AppState, config::IpNet};

/// Peer connection details used for session records, audit metadata, and rate
/// limiting.
///
/// The TCP peer address is authoritative unless it belongs to an explicitly
/// configured trusted proxy. Only then is `X-Forwarded-For` consulted, and only
/// from the right-hand side, because every proxy appends the address it saw.
/// Client-supplied entries to the left of the real client are never trusted.
#[derive(Debug, Clone)]
pub struct ClientInfo {
    pub ip: IpAddr,
    pub user_agent: Option<String>,
}

impl FromRequestParts<AppState> for ClientInfo {
    type Rejection = std::convert::Infallible;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let peer = parts
            .extensions
            .get::<ConnectInfo<SocketAddr>>()
            .map(|connect_info| connect_info.0.ip())
            .unwrap_or(IpAddr::V4(Ipv4Addr::LOCALHOST));

        let ip = if state.config.trusts_proxy(peer) {
            resolve_client_ip(
                peer,
                &forwarded_addresses(parts),
                &state.config.trusted_proxy_cidrs,
            )
        } else {
            peer
        };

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

/// Walk `X-Forwarded-For` from right to left. Each iteration only accepts the
/// next address when the current one is a trusted proxy; the first untrusted
/// address is the real client.
fn resolve_client_ip(peer: IpAddr, forwarded: &[IpAddr], trusted: &[IpNet]) -> IpAddr {
    let mut current = peer;
    for address in forwarded.iter().rev() {
        if !is_trusted(current, trusted) {
            break;
        }
        current = *address;
    }
    current
}

fn is_trusted(address: IpAddr, trusted: &[IpNet]) -> bool {
    trusted.iter().any(|network| network.contains(address))
}

fn forwarded_addresses(parts: &Parts) -> Vec<IpAddr> {
    parts
        .headers
        .get_all("x-forwarded-for")
        .iter()
        .filter_map(|value| value.to_str().ok())
        .flat_map(|value| value.split(','))
        .filter_map(parse_forwarded_ip)
        .collect()
}

/// Accept the common `X-Forwarded-For` formats: bare IPv4/IPv6, `IPv4:port`,
/// and bracketed `[IPv6]:port`. Anything else is ignored rather than guessed.
fn parse_forwarded_ip(raw: &str) -> Option<IpAddr> {
    let value = raw.trim().trim_matches('"');
    if value.is_empty() || value.eq_ignore_ascii_case("unknown") {
        return None;
    }

    if let Ok(address) = value.parse::<IpAddr>() {
        return Some(address);
    }

    if let Some(rest) = value.strip_prefix('[') {
        let (address, _) = rest.split_once(']')?;
        return address.parse().ok();
    }

    if let Some((host, port)) = value.rsplit_once(':')
        && !port.is_empty()
        && port.bytes().all(|byte| byte.is_ascii_digit())
        && let Ok(address) = host.parse::<IpAddr>()
    {
        return Some(address);
    }

    None
}

#[cfg(test)]
mod tests {
    use std::net::IpAddr;

    use super::{parse_forwarded_ip, resolve_client_ip};
    use crate::config::IpNet;

    fn ip(value: &str) -> IpAddr {
        value.parse().expect("test IP should parse")
    }

    fn networks(values: &[&str]) -> Vec<IpNet> {
        values
            .iter()
            .map(|value| IpNet::parse(value).expect("test CIDR should parse"))
            .collect()
    }

    #[test]
    fn untrusted_peer_cannot_spoof_forwarded_for() {
        let peer = ip("198.51.100.20");
        let forwarded = [ip("203.0.113.9")];
        assert_eq!(
            resolve_client_ip(peer, &forwarded, &networks(&["172.28.0.0/24"])),
            peer
        );
    }

    #[test]
    fn trusted_proxy_uses_rightmost_forwarded_address() {
        let peer = ip("172.28.0.2");
        let forwarded = [ip("192.0.2.55"), ip("203.0.113.9")];
        assert_eq!(
            resolve_client_ip(peer, &forwarded, &networks(&["172.28.0.0/24"])),
            ip("203.0.113.9")
        );
    }

    #[test]
    fn chain_of_trusted_proxies_walks_to_the_client() {
        let peer = ip("172.28.0.3");
        let forwarded = [ip("203.0.113.9"), ip("172.28.0.2"), ip("172.28.0.4")];
        assert_eq!(
            resolve_client_ip(peer, &forwarded, &networks(&["172.28.0.0/24"])),
            ip("203.0.113.9")
        );
    }

    #[test]
    fn malformed_entries_are_ignored() {
        assert_eq!(parse_forwarded_ip(" 203.0.113.9 "), Some(ip("203.0.113.9")));
        assert_eq!(
            parse_forwarded_ip("203.0.113.9:443"),
            Some(ip("203.0.113.9"))
        );
        assert_eq!(
            parse_forwarded_ip("[2001:db8::1]:443"),
            Some(ip("2001:db8::1"))
        );
        assert_eq!(parse_forwarded_ip("2001:db8::1"), Some(ip("2001:db8::1")));
        assert_eq!(parse_forwarded_ip("unknown"), None);
        assert_eq!(parse_forwarded_ip("not-an-ip"), None);
        assert_eq!(parse_forwarded_ip(""), None);
    }
}
