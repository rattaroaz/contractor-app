//! Repository traits, UnitOfWork, HLC, and sync metadata. No rusqlite.

mod backend;
mod checksum;
mod clock;
mod error;
mod hlc;
mod meta;
mod uow;

pub use backend::{BackendHealth, BackendKind, ENTITY_TABLES, EntityRow, Store, TenantSession};
pub use checksum::{canonical_field, canonical_json, canonical_row, table_checksum};
pub use clock::{Clock, FakeClock, SystemClock};
pub use error::StorageError;
pub use hlc::{ClockAhead, HLC_DRIFT_LIMIT_MS, Hlc};
pub use meta::{ChangeRecord, OutboxEntry, OutboxOp, SyncMeta};
pub use uow::{Repository, UnitOfWork};
