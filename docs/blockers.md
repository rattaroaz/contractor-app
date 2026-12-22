# Blockers and fallbacks

- P1-20: backup encryption interface is in `ca-files` (`BackupEncryptor`). No vetted passphrase KDF/AEAD crate was added in this change; encryption remains deferred.
- P1-25: this VM has one display (`VNC-0`). Multi-window restore across monitors was not exercised. The shell uses in-window tabs/panels, saves window size, and resets off-screen coordinates to `40,40`. Multi-monitor FPS budget is recorded as unmeasured on this single display.
- P1-26: egui 0.38 provides an in-window menu bar. OS-native menu bars are not available from the current eframe stack.
- P1-39: `craft-ipc` speaks the Craft Link protocol, not MCP JSON-RPC. Local MCP uses a user-restricted Unix socket (`mcp.sock`, mode 0600) carrying MCP JSON-RPC with token auth.
- P0-38 macOS detection uses `stat -f %T`. This Linux run verified UNC and Linux mountinfo refusal; macOS was not executed here.
- Phase 0 carry-overs P0-A06, P0-A07, P0-G5 remain as recorded in `docs/evidence/phase-0.md`.
