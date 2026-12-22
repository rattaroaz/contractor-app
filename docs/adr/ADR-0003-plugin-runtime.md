# ADR-0003 Plugin runtime

## Decision

Phase 7 uses a sandboxed Rhai-subset interpreter in `ca-plugin-host`. Scripts have no filesystem, network, or process access unless the manifest grants that capability. Instruction fuel, a memory cap, and a wall-clock timeout stop runaway plugins. A plugin crash returns an error and does not abort the desktop process.

Wasmtime was considered for WASM plugins and deferred: the standalone desktop needs a small, auditable host, and trade packs are data-only unless they reference a signed plugin.

## Consequences

Plugin writes are staged through `app-commands` as a scoped agent principal. Host functions never open `UnitOfWork` directly.
