//! Portal authentication helpers: magic links, CSRF, and pricing visibility.

use sha2::{Digest, Sha256};

/// CSRF header name.
pub const CSRF_HEADER: &str = "x-csrf-token";

/// Portal user kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PortalKind {
    /// Client.
    Client,
    /// Subcontractor.
    Sub,
    /// Field crew.
    Crew,
}

impl PortalKind {
    /// Parse storage text.
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "client" => Some(Self::Client),
            "sub" => Some(Self::Sub),
            "crew" => Some(Self::Crew),
            _ => None,
        }
    }

    /// Storage text.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Client => "client",
            Self::Sub => "sub",
            Self::Crew => "crew",
        }
    }
}

/// Magic link record.
#[derive(Clone, Debug)]
pub struct MagicLink {
    /// Token hash.
    pub token_hash: String,
    /// Expiry unix seconds.
    pub expires_at: i64,
    /// Used timestamp, if consumed.
    pub used_at: Option<i64>,
}

/// Hash a token for storage.
pub fn hash_token(token: &str) -> String {
    hex::encode(Sha256::digest(token.as_bytes()))
}

/// Magic links expire and are single-use.
pub fn magic_link_valid(link: &MagicLink, presented: &str, now: i64) -> bool {
    link.used_at.is_none() && now <= link.expires_at && hash_token(presented) == link.token_hash
}

/// CSRF double-submit check.
pub fn csrf_ok(cookie: &str, header: &str) -> bool {
    !cookie.is_empty() && cookie == header
}

/// Crew never sees margins or pricing unless permitted.
pub fn portal_can_see_pricing(kind: PortalKind, permitted: bool) -> bool {
    match kind {
        PortalKind::Crew => permitted,
        PortalKind::Client | PortalKind::Sub => true,
    }
}
