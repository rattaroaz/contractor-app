//! Desktop sync client: outbox compaction, HTTP push/pull, apply, migration, and token storage.

mod apply;
mod http;
mod keychain;
mod migrate;
mod outbox;

pub use apply::{ApplyReport, apply_pulled, recompute_invoice_totals, snapshot_tables};
pub use http::{HttpClient, SyncHttp, put_blob};
pub use keychain::{load_token, store_token};
pub use migrate::{MigrationPlan, checksum_tables, export_company_rows, import_rows};
pub use outbox::{CompactBatch, compact_unpushed, mark_pushed, pending_count, retain_standalone_outbox};

use ca_sync_protocol::{Change, PROTOCOL_VERSION, PullResponse, PushRequest, PushResponse};

/// High-level sync status shown in the desktop chrome.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SyncStatus {
    /// No server configured.
    Standalone,
    /// Connected and idle.
    Connected {
        /// Last successful sync time.
        last_sync: String,
    },
    /// Push or pull in progress.
    Syncing,
    /// Offline with queued work.
    Offline {
        /// Unpushed outbox rows.
        pending: usize,
    },
    /// Open review conflicts.
    Conflicts {
        /// Open conflict count.
        open: usize,
    },
    /// Last error, including clock_ahead.
    Error {
        /// Human-readable detail.
        detail: String,
        /// Blocked outbox entries.
        blocked: usize,
    },
}

impl SyncStatus {
    /// Chrome label.
    pub fn label(&self) -> String {
        match self {
            Self::Standalone => "Standalone".into(),
            Self::Connected { last_sync } => format!("Connected ({last_sync})"),
            Self::Syncing => "Syncing".into(),
            Self::Offline { pending } => format!("Offline ({pending} pending)"),
            Self::Conflicts { open } => format!("Conflicts ({open})"),
            Self::Error { detail, blocked } => format!("Error ({blocked} blocked): {detail}"),
        }
    }
}

/// Build a protocol-versioned push request.
pub fn push_request(device_id: &str, company_id: &str, changes: Vec<Change>) -> PushRequest {
    PushRequest {
        protocol_version: PROTOCOL_VERSION,
        device_id: device_id.into(),
        company_id: company_id.into(),
        changes,
    }
}

/// True when a pull page asks the client to re-snapshot.
pub fn needs_resnapshot(page: &PullResponse) -> bool {
    page.resync_required
}

/// True when every push result is accepted, merged, or an idempotent replay.
pub fn push_ok(response: &PushResponse) -> bool {
    response
        .results
        .iter()
        .all(|result| matches!(result.status.as_str(), "accepted" | "merged" | "ignored"))
}
