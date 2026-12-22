# Phase 1 evidence

Toolchain: `rustc 1.95.0`, `cargo 1.95.0`. Branch `feat/phase-1-desktop-shell`. Version `0.2.4`. Proof is kept in a proof directory outside git.

| Check | Result |
|---|---|
| `cargo fmt --all --check` | pass |
| `cargo clippy --workspace --all-targets -- -D warnings` | pass |
| `cargo test --workspace --locked` ×3 | 81 passed, 0 failed, identical counts |
| `cargo build --release --locked` | 0 warnings |
| Release flags | `--automation`, `--data-dir`, `--measure`, `--state`, `--scroll-x`, `--exercise-keys` exit 2 |
| `cargo deny check` | advisories ok, bans ok, licenses ok, sources ok |
| `scripts/check-deps.sh` | pass |

Round 2 UI gate, dashboard light, 3 runs:

| Size | fit-scale | overflow | widgets | width × height |
|---|---|---|---|---|
| 1024×768 | 1 | 0 | 6 | 1023.66 × 768.00 |
| 1280×800 | 1 | 0 | 6 | 1280.34 × 800.34 |
| 1400×900 | 1 | 0 | 6 | 1399.59 × 900.38 |

Review Queue at `1024×768`, empty and seeded, light and dark: `Bulk approve low` is fully visible, filter fields are 120px, timestamps are fully visible, and the probe reports `overflow_count: 0` with a non-empty widget list. The new-proposal toast uses light text on a dark surface.

P1-G4 stays unchecked because PR #2 is not merged.
