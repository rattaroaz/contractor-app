//! Idempotent integration queue worker helpers.

use serde::{Deserialize, Serialize};

/// Queue status values from P10-04.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum QueueStatus {
    /// Waiting.
    Pending,
    /// Claimed by a worker.
    InProgress,
    /// Provider accepted.
    Succeeded,
    /// Retryable or permanent failure.
    Failed,
    /// Human review.
    Conflict,
    /// Intentionally skipped.
    Skipped,
}

impl QueueStatus {
    /// Storage text.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::InProgress => "in_progress",
            Self::Succeeded => "succeeded",
            Self::Failed => "failed",
            Self::Conflict => "conflict",
            Self::Skipped => "skipped",
        }
    }
}

/// One queue row.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct QueueItem {
    /// Id.
    pub id: String,
    /// Provider.
    pub provider: String,
    /// Entity table.
    pub entity_table: String,
    /// Entity id.
    pub entity_id: String,
    /// Operation.
    pub operation: String,
    /// Stable idempotency key.
    pub idempotency_key: String,
    /// Payload hash.
    pub payload_hash: String,
    /// Status.
    pub status: String,
    /// Attempts.
    pub attempts: i64,
    /// External id if known.
    pub external_id: Option<String>,
}

/// Exponential backoff with a cap.
#[derive(Clone, Debug)]
pub struct Backoff {
    /// Next delay in seconds.
    pub delay_secs: u64,
}

/// Worker decision after one attempt.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WorkerDecision {
    /// Mark succeeded.
    Succeeded {
        /// External id.
        external_id: String,
    },
    /// Retry later.
    Retry {
        /// Delay seconds.
        delay_secs: u64,
    },
    /// Dead letter.
    DeadLetter,
    /// Open a conflict.
    Conflict,
}

/// Next exponential backoff, honoring Retry-After when present.
pub fn next_backoff(attempts: i64, retry_after_secs: Option<u64>) -> Backoff {
    if let Some(wait) = retry_after_secs {
        return Backoff {
            delay_secs: wait.max(1),
        };
    }
    let shift = attempts.clamp(0, 8) as u32;
    let delay = 2u64.saturating_pow(shift).min(300);
    Backoff {
        delay_secs: delay.max(1),
    }
}

/// Dead-letter after too many attempts.
pub fn should_dead_letter(attempts: i64) -> bool {
    attempts >= 8
}

/// Map an HTTP status to a worker action.
pub fn classify_http(status: u16, retry_after_secs: Option<u64>, attempts: i64) -> WorkerDecision {
    if status == 429 || status == 503 {
        return WorkerDecision::Retry {
            delay_secs: next_backoff(attempts, retry_after_secs).delay_secs,
        };
    }
    if (500..600).contains(&status) {
        if should_dead_letter(attempts) {
            WorkerDecision::DeadLetter
        } else {
            WorkerDecision::Retry {
                delay_secs: next_backoff(attempts, retry_after_secs).delay_secs,
            }
        }
    } else if status == 409 {
        WorkerDecision::Conflict
    } else if should_dead_letter(attempts) {
        WorkerDecision::DeadLetter
    } else {
        WorkerDecision::Retry {
            delay_secs: next_backoff(attempts, None).delay_secs,
        }
    }
}
