//! Hook URL checks: HTTPS required except localhost; private addresses blocked unless LAN hooks allowed.

use std::net::{IpAddr, Ipv6Addr};

/// Classification of a hook target.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HookTarget {
    /// Allowed public HTTPS URL.
    Allowed,
    /// Localhost HTTP(S) allowed for testing.
    Localhost,
    /// Rejected.
    Rejected(String),
}

/// Classify a hook URL.
pub fn classify_hook_url(url: &str, allow_lan: bool) -> HookTarget {
    let lower = url.trim().to_ascii_lowercase();
    let Some((scheme, rest)) = lower.split_once("://") else {
        return HookTarget::Rejected("hook URL must include a scheme".into());
    };
    let hostport = rest.split('/').next().unwrap_or("");
    let host = hostport
        .split(':')
        .next()
        .unwrap_or("")
        .trim_matches(|c| c == '[' || c == ']');
    if host == "localhost" || host == "127.0.0.1" || host == "::1" {
        return HookTarget::Localhost;
    }
    if scheme != "https" {
        return HookTarget::Rejected("hook endpoints must be HTTPS".into());
    }
    if let Ok(ip) = host.parse::<IpAddr>()
        && is_private(ip)
        && !allow_lan
    {
        return HookTarget::Rejected("private or link-local hook targets are blocked".into());
    }
    if !allow_lan && (host.ends_with(".local") || host.ends_with(".lan")) {
        return HookTarget::Rejected("LAN hook targets require admin approval".into());
    }
    HookTarget::Allowed
}

fn is_private(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => {
            v4.is_private()
                || v4.is_loopback()
                || v4.is_link_local()
                || v4.is_unspecified()
                || v4.octets()[0] == 169 && v4.octets()[1] == 254
        }
        IpAddr::V6(v6) => {
            v6.is_loopback() || v6.is_unique_local() || v6.is_unicast_link_local() || v6 == Ipv6Addr::UNSPECIFIED
        }
    }
}
