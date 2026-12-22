# Contractor Production Application

Local-first native desktop application for contractor production work, with an optional central server and bidirectional offline-first sync.

This repository is in **Phase 11**: production packaging, installers, security hardening, soak/chaos tests, and the release pipeline. Workspace version is `1.1.0`.

## Requirements

- Rust 1.95.0 (`rust-toolchain.toml`)
- Git submodules (`vendor/craft-libs` at the SHA recorded in `docs/craft-libs-pin.md`)

```bash
git submodule update --init --recursive
cargo build --workspace --locked
cargo test --workspace
```

## Layout

See `docs/ROADMAP.md` Section 2 and `docs/architecture.md`.

Proof screenshots and recordings live in `.evidence/` and are not committed.
