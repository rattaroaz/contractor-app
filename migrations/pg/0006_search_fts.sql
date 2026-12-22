-- Phase 2 full-text search. FTS shadow tables are exempt from sync columns (Section 3).
-- Index maintenance is performed by the UnitOfWork write path, not by triggers.
-- Soft-deleted rows are removed from the index; restore re-adds them.

-- FTS5 is replaced by tsvector indexes in 0028_rls_fts.sql
