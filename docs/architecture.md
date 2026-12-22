# Architecture

Phase 0 workspace for the contractor production application.

- `core-domain`: Money (integer minor units), basis-point percentages, UUIDv7 ids, actor model, company time zone and DST rules.
- `storage-core`: HLC, clock, sync metadata, UnitOfWork traits.
- `storage-sqlite`: WAL, `synchronous=FULL`, foreign keys, migrations, UnitOfWork.
- `sync-protocol`: delta envelope, content hash, LWW helper.
- `app-commands`: the only write choke point, including dry-run and proposal staging.
- `agent-mcp`: transport-independent tool registry and token hashing.
- `doc-engine` / `files`: headless adapters over craft-libs.
- `ui-adapters`: UI traits. After ADR-0001 the implementation target is upstream egui 0.38.1.

SQLite durability default is `synchronous=FULL`. A later `NORMAL` option would be a documented crash-loss tradeoff; Phase 0 does not offer it.

Database files on NFS, CIFS/SMB, or UNC paths are refused.
