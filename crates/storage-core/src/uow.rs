use crate::StorageError;

/// Marker trait for repositories. Writes happen only inside a [`UnitOfWork`].
pub trait Repository {
    /// Storage error type is unified at the unit of work.
    fn name(&self) -> &'static str;
}

/// Atomic write boundary. Commit persists business rows, change_log, outbox, and domain events together.
pub trait UnitOfWork {
    /// Commit the transaction.
    fn commit(&mut self) -> Result<(), StorageError>;
    /// Roll back the transaction.
    fn rollback(&mut self) -> Result<(), StorageError>;
}
