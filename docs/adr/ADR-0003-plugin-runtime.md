# ADR-0003 Plugin runtime

## Decision

Phase 7 uses the Rhai 1.27.0 engine in `ca-plugin-host`, pinned exactly in the workspace `Cargo.toml`. Scripts have no filesystem, network, or process access unless the manifest grants that capability. Instruction fuel (`set_max_operations`), string/array/map caps, and a wall-clock timeout stop runaway plugins. A plugin crash returns an error and does not abort the desktop process.

Legacy line scripts (`fs_read`, `http_get`, `read`, `write`, `loop forever`) remain supported so existing sandbox tests keep the same capability checks.

Wasmtime was considered for WASM plugins and deferred: the standalone desktop needs a small, auditable host, and trade packs are data-only unless they reference a signed plugin.

Sources: Rhai book (`https://rhai.rs/book/`) and crates.io `rhai` 1.27.0.

## Consequences

Plugin writes are staged through `app-commands` as a scoped agent principal. Host functions never open `UnitOfWork` directly. `eval` is disabled.