# SQL dialect notes

Shared logic uses a restricted subset: `SELECT`, `INSERT`, `UPDATE`, `ORDER BY`, `LIMIT`, and bound parameters.

| Topic | SQLite | PostgreSQL |
|---|---|---|
| Upsert | `INSERT OR IGNORE` / `ON CONFLICT` | `ON CONFLICT` |
| JSON | TEXT | JSONB |
| Booleans | INTEGER 0/1 | BOOLEAN |
| Timestamps | RFC 3339 TEXT | TIMESTAMPTZ |
| Ids | TEXT UUID | UUID |
| Money | INTEGER minor units | BIGINT minor units |
| HLC | TEXT | TEXT |
| Search | FTS5 | `tsvector` + GIN and `pg_trgm` |
| Append-only | RAISE triggers | REVOKE plus BEFORE triggers |

Canonical checksum serialization is defined in `ca_storage_core::checksum` and used by cross-backend verification.
