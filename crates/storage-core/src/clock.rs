use std::sync::Mutex;

/// Injectable clock. Tests never depend on wall time.
pub trait Clock: Send + Sync {
    /// UTC milliseconds since the Unix epoch.
    fn now_ms(&self) -> i64;
}

/// System clock.
#[derive(Debug, Default)]
pub struct SystemClock;

impl Clock for SystemClock {
    fn now_ms(&self) -> i64 {
        use std::time::{SystemTime, UNIX_EPOCH};
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis() as i64)
            .unwrap_or(0)
    }
}

/// Controllable clock for tests.
#[derive(Debug)]
pub struct FakeClock {
    now: Mutex<i64>,
}

impl FakeClock {
    /// Start at `now_ms`.
    pub fn new(now_ms: i64) -> Self {
        Self {
            now: Mutex::new(now_ms),
        }
    }

    /// Set the current time.
    pub fn set(&self, now_ms: i64) {
        *self.now.lock().expect("clock") = now_ms;
    }

    /// Advance by `delta_ms`.
    pub fn advance(&self, delta_ms: i64) {
        *self.now.lock().expect("clock") += delta_ms;
    }
}

impl Clock for FakeClock {
    fn now_ms(&self) -> i64 {
        *self.now.lock().expect("clock")
    }
}
