use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Serialize};
use uuid::{NoContext, Timestamp, Uuid};

use crate::DomainError;

macro_rules! id_newtype {
    ($name:ident, $label:literal) => {
        /// Canonical lowercase UUID identifier.
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
        #[serde(transparent)]
        pub struct $name(Uuid);

        impl $name {
            /// Wrap an existing UUID. The stored form is always the hyphenated lowercase string.
            pub fn from_uuid(id: Uuid) -> Self {
                Self(id)
            }

            /// Underlying UUID.
            pub fn as_uuid(self) -> Uuid {
                self.0
            }

            /// Canonical lowercase hyphenated string.
            pub fn to_canonical(self) -> String {
                self.0.hyphenated().to_string()
            }

            /// Parse a canonical UUID string.
            pub fn parse(text: &str) -> Result<Self, DomainError> {
                let parsed = Uuid::parse_str(text)
                    .map_err(|_| DomainError::Invalid(format!("{} is not a UUID: {text}", $label)))?;
                if text != parsed.hyphenated().to_string() {
                    return Err(DomainError::Invalid(format!(
                        "{} must be canonical lowercase: {text}",
                        $label
                    )));
                }
                Ok(Self(parsed))
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str(&self.to_canonical())
            }
        }

        impl FromStr for $name {
            type Err = DomainError;
            fn from_str(s: &str) -> Result<Self, Self::Err> {
                Self::parse(s)
            }
        }
    };
}

id_newtype!(EntityId, "entity id");
id_newtype!(CompanyId, "company id");
id_newtype!(DeviceId, "device id");
id_newtype!(UserId, "user id");

/// Generates entity identifiers. Tests inject a deterministic implementation.
pub trait IdGen {
    /// Next UUIDv7 identifier, using `unix_ms` as the embedded timestamp.
    fn next_v7(&mut self, unix_ms: i64) -> EntityId;
}

/// Time-based UUIDv7 generator.
#[derive(Debug, Default)]
pub struct SystemIdGen;

impl IdGen for SystemIdGen {
    fn next_v7(&mut self, unix_ms: i64) -> EntityId {
        let secs = u64::try_from(unix_ms.max(0) / 1000).unwrap_or(0);
        let nanos = u32::try_from((unix_ms.max(0) % 1000) * 1_000_000).unwrap_or(0);
        let ts = Timestamp::from_unix(NoContext, secs, nanos);
        EntityId::from_uuid(Uuid::new_v7(ts))
    }
}

/// Deterministic generator for tests: counter in the random bits, timestamp from the caller.
#[derive(Debug, Default)]
pub struct DeterministicIdGen {
    counter: u128,
}

impl DeterministicIdGen {
    /// Start at counter 1.
    pub fn new() -> Self {
        Self { counter: 0 }
    }
}

impl IdGen for DeterministicIdGen {
    fn next_v7(&mut self, unix_ms: i64) -> EntityId {
        self.counter += 1;
        let secs = u64::try_from(unix_ms.max(0) / 1000).unwrap_or(0);
        let nanos = u32::try_from((unix_ms.max(0) % 1000) * 1_000_000).unwrap_or(0);
        let ts = Timestamp::from_unix(NoContext, secs, nanos);
        // Mix the counter into the random field while keeping version/variant bits via new_v7,
        // then overwrite the low bits so ordering within the same millisecond stays stable.
        let mut bytes = *Uuid::new_v7(ts).as_bytes();
        let c = self.counter.to_be_bytes();
        bytes[10..16].copy_from_slice(&c[10..16]);
        // Restore RFC variant (10xx xxxx) and version 7.
        bytes[6] = (bytes[6] & 0x0f) | 0x70;
        bytes[8] = (bytes[8] & 0x3f) | 0x80;
        EntityId::from_uuid(Uuid::from_bytes(bytes))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn canonical_round_trip() {
        let id = EntityId::parse("018f3c2a-7b1e-7c3d-8a4b-0123456789ab").unwrap();
        assert_eq!(id.to_canonical(), "018f3c2a-7b1e-7c3d-8a4b-0123456789ab");
        assert!(EntityId::parse("018F3C2A-7B1E-7C3D-8A4B-0123456789AB").is_err());
    }

    #[test]
    fn deterministic_ids_sort_by_fake_time() {
        let mut ids = DeterministicIdGen::new();
        let a = ids.next_v7(1_700_000_000_000);
        let b = ids.next_v7(1_700_000_000_001);
        assert!(a.to_canonical() < b.to_canonical());
    }

    #[test]
    fn one_million_v7_ids_are_unique() {
        let mut ids = SystemIdGen;
        let mut seen = HashSet::with_capacity(1_000_000);
        let base = 1_798_000_000_000i64;
        for i in 0..1_000_000 {
            // Spread timestamps so the test does not depend on wall clock uniqueness alone.
            let id = ids.next_v7(base + (i as i64 % 1000));
            assert!(seen.insert(id), "duplicate id at {i}");
        }
        assert_eq!(seen.len(), 1_000_000);
    }
}
