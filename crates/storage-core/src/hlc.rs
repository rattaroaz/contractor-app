use std::fmt;

use ca_core_domain::DeviceId;
use serde::{Deserialize, Serialize};

use crate::{Clock, StorageError};

/// Default maximum remote clock lead: 5 minutes.
pub const HLC_DRIFT_LIMIT_MS: i64 = 5 * 60 * 1000;

/// Hybrid logical clock. Encoding is `<physical_ms:013>-<logical:05>-<device_id:36>`.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Hlc {
    physical_ms: i64,
    logical: u32,
    device_id: DeviceId,
}

/// Remote HLC rejected because it is ahead of local time by more than the drift limit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClockAhead {
    /// Remote physical time.
    pub remote_physical_ms: i64,
    /// Local physical time.
    pub local_physical_ms: i64,
}

impl Hlc {
    /// Construct parts. `logical` must be <= 99999.
    pub fn new(physical_ms: i64, logical: u32, device_id: DeviceId) -> Result<Self, StorageError> {
        if !(0..=99_999).contains(&logical) {
            return Err(StorageError::Invalid("HLC logical counter out of range".into()));
        }
        if physical_ms < 0 {
            return Err(StorageError::Invalid("HLC physical time must be >= 0".into()));
        }
        Ok(Self {
            physical_ms,
            logical,
            device_id,
        })
    }

    /// Physical milliseconds.
    pub fn physical_ms(&self) -> i64 {
        self.physical_ms
    }

    /// Logical counter.
    pub fn logical(&self) -> u32 {
        self.logical
    }

    /// Device.
    pub fn device_id(&self) -> DeviceId {
        self.device_id
    }

    /// Fixed-width sortable encoding.
    pub fn encode(&self) -> String {
        format!(
            "{:013}-{:05}-{}",
            self.physical_ms,
            self.logical,
            self.device_id.to_canonical()
        )
    }

    /// Parse the canonical encoding.
    pub fn parse(text: &str) -> Result<Self, StorageError> {
        let parts: Vec<&str> = text.splitn(3, '-').collect();
        // UUID contains hyphens, so split carefully: 13 digits, 5 digits, rest.
        if text.len() < 13 + 1 + 5 + 1 + 36 {
            return Err(StorageError::Invalid(format!("bad HLC {text}")));
        }
        let physical = text.get(0..13).ok_or_else(|| StorageError::Invalid("bad HLC".into()))?;
        let logical = text
            .get(14..19)
            .ok_or_else(|| StorageError::Invalid("bad HLC".into()))?;
        let device = text.get(20..).ok_or_else(|| StorageError::Invalid("bad HLC".into()))?;
        if text.as_bytes().get(13) != Some(&b'-') || text.as_bytes().get(19) != Some(&b'-') {
            return Err(StorageError::Invalid(format!("bad HLC {text}")));
        }
        let _ = parts;
        let physical_ms = physical
            .parse::<i64>()
            .map_err(|_| StorageError::Invalid(format!("bad HLC physical {text}")))?;
        let logical = logical
            .parse::<u32>()
            .map_err(|_| StorageError::Invalid(format!("bad HLC logical {text}")))?;
        let device_id = DeviceId::parse(device).map_err(|e| StorageError::Invalid(e.to_string()))?;
        Self::new(physical_ms, logical, device_id)
    }

    /// Local event: physical = max(last.physical, now); logical increments if physical did not advance.
    pub fn tick_local(last: &Hlc, clock: &dyn Clock, device_id: DeviceId) -> Hlc {
        let now = clock.now_ms().max(0);
        if now > last.physical_ms {
            Hlc {
                physical_ms: now,
                logical: 0,
                device_id,
            }
        } else if last.logical >= 99_999 {
            Hlc {
                physical_ms: last.physical_ms.saturating_add(1),
                logical: 0,
                device_id,
            }
        } else {
            Hlc {
                physical_ms: last.physical_ms,
                logical: last.logical + 1,
                device_id,
            }
        }
    }

    /// Receive a remote HLC. Rejects clocks more than `drift_limit_ms` ahead of local time.
    pub fn receive(
        last: &Hlc,
        remote: &Hlc,
        clock: &dyn Clock,
        device_id: DeviceId,
        drift_limit_ms: i64,
    ) -> Result<Hlc, ClockAhead> {
        let now = clock.now_ms().max(0);
        if remote.physical_ms > now + drift_limit_ms {
            return Err(ClockAhead {
                remote_physical_ms: remote.physical_ms,
                local_physical_ms: now,
            });
        }
        let physical = last.physical_ms.max(remote.physical_ms).max(now);
        let logical = if physical == last.physical_ms && physical == remote.physical_ms {
            last.logical.max(remote.logical).saturating_add(1)
        } else if physical == last.physical_ms {
            last.logical.saturating_add(1)
        } else if physical == remote.physical_ms {
            remote.logical.saturating_add(1)
        } else {
            0
        };
        if logical > 99_999 {
            Ok(Hlc {
                physical_ms: physical.saturating_add(1),
                logical: 0,
                device_id,
            })
        } else {
            Ok(Hlc {
                physical_ms: physical,
                logical,
                device_id,
            })
        }
    }
}

impl fmt::Display for Hlc {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.encode())
    }
}

impl PartialOrd for Hlc {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Hlc {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.encode().cmp(&other.encode())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::FakeClock;
    use ca_core_domain::DeviceId;
    use proptest::prelude::*;

    fn device(n: u8) -> DeviceId {
        DeviceId::parse(&format!("018f3c2a-7b1e-7c3d-8a4b-0123456789a{n}")).unwrap()
    }

    #[test]
    fn logical_ceiling_bumps_physical_time() {
        let clock = FakeClock::new(1_000);
        let d = device(1);
        let last = Hlc::new(1_000, 99_999, d).unwrap();
        let next = Hlc::tick_local(&last, &clock, d);
        assert_eq!(next.physical_ms(), 1_001);
        assert_eq!(next.logical(), 0);
    }

    #[test]
    fn encoding_example_width() {
        let h = Hlc::new(1_798_000_000_000, 0, device(1)).unwrap();
        let enc = h.encode();
        assert_eq!(enc.len(), 13 + 1 + 5 + 1 + 36);
        assert!(enc.starts_with("1798000000000-00000-"));
        assert_eq!(Hlc::parse(&enc).unwrap(), h);
    }

    #[test]
    fn local_tick_never_goes_backwards_when_clock_rewinds() {
        let clock = FakeClock::new(1_000);
        let d = device(1);
        let mut last = Hlc::new(1_000, 0, d).unwrap();
        clock.set(900);
        let next = Hlc::tick_local(&last, &clock, d);
        assert!(next.encode() > last.encode());
        last = next;
        clock.set(800);
        let next = Hlc::tick_local(&last, &clock, d);
        assert!(next.encode() > last.encode());
    }

    #[test]
    fn receive_table() {
        let clock = FakeClock::new(5_000);
        let local_dev = device(1);
        let remote_dev = device(2);
        let last = Hlc::new(4_000, 2, local_dev).unwrap();

        // remote physical ahead of last but not ahead of now+drift
        let remote = Hlc::new(4_500, 1, remote_dev).unwrap();
        let got = Hlc::receive(&last, &remote, &clock, local_dev, HLC_DRIFT_LIMIT_MS).unwrap();
        assert_eq!(got.physical_ms(), 5_000);
        assert_eq!(got.logical(), 0);

        // same physical as last and remote: max logical + 1
        let clock = FakeClock::new(4_000);
        let remote = Hlc::new(4_000, 7, remote_dev).unwrap();
        let got = Hlc::receive(&last, &remote, &clock, local_dev, HLC_DRIFT_LIMIT_MS).unwrap();
        assert_eq!(got.physical_ms(), 4_000);
        assert_eq!(got.logical(), 8);

        // remote too far ahead
        let clock = FakeClock::new(1_000);
        let remote = Hlc::new(1_000 + HLC_DRIFT_LIMIT_MS + 1, 0, remote_dev).unwrap();
        let err = Hlc::receive(&last, &remote, &clock, local_dev, HLC_DRIFT_LIMIT_MS).unwrap_err();
        assert_eq!(err.remote_physical_ms, 1_000 + HLC_DRIFT_LIMIT_MS + 1);
    }

    proptest! {
        #[test]
        fn encoding_order_matches_tuple(
            p1 in 0i64..1_000_000,
            l1 in 0u32..1000,
            p2 in 0i64..1_000_000,
            l2 in 0u32..1000,
            d1 in 1u8..3,
            d2 in 1u8..3,
        ) {
            let a = Hlc::new(p1, l1, device(d1)).unwrap();
            let b = Hlc::new(p2, l2, device(d2)).unwrap();
            let tuple_ord = (a.physical_ms(), a.logical(), a.device_id().to_canonical())
                .cmp(&(b.physical_ms(), b.logical(), b.device_id().to_canonical()));
            prop_assert_eq!(a.encode().cmp(&b.encode()), tuple_ord);
        }
    }
}
