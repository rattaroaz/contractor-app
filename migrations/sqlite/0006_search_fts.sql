-- Phase 2 full-text search. FTS shadow tables are exempt from sync columns (Section 3).
-- Index maintenance is performed by the UnitOfWork write path, not by triggers.
-- Soft-deleted rows are removed from the index; restore re-adds them.

CREATE VIRTUAL TABLE search_index USING fts5(
    entity_table,
    entity_id UNINDEXED,
    company_id UNINDEXED,
    title,
    body,
    tokenize = 'unicode61 remove_diacritics 2',
    prefix = '2 3 4'
);
