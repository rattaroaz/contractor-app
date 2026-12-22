# ADR-0002: Local data locations

## Status

Accepted for Phase 1.

## Context

The standalone desktop app stores its database, blobs, settings, cache, backups, and logs on the local machine. Paths must be OS-appropriate and never live on a detected network filesystem.

## Decision

The application name used in directory paths is `contractor-app`.

| Role | Linux | macOS | Windows |
|---|---|---|---|
| Data (SQLite DB + `blobs/`) | `$XDG_DATA_HOME/contractor-app` or `~/.local/share/contractor-app` | `~/Library/Application Support/contractor-app` | `%APPDATA%\contractor-app` |
| Config (settings TOML, layout) | `$XDG_CONFIG_HOME/contractor-app` or `~/.config/contractor-app` | `~/Library/Application Support/contractor-app` | `%APPDATA%\contractor-app` |
| Cache | `$XDG_CACHE_HOME/contractor-app` or `~/.cache/contractor-app` | `~/Library/Caches/contractor-app` | `%LOCALAPPDATA%\contractor-app\cache` |
| Backups | `<data>/backups` | `<data>/backups` | `<data>\backups` |
| Logs | `<data>/logs` | `<data>/logs` | `<data>\logs` |

Development and test builds accept `--data-dir <path>`, which places data, config, cache, backups, and logs under that directory. Release builds reject `--data-dir` and `--automation`.

Database files on NFS, CIFS/SMB, AFP, WebDAV, or UNC paths are refused. Linux uses `/proc/self/mountinfo`. macOS uses `stat -f %T`. Windows uses the `\\` UNC prefix. Detection is best-effort; an unknown filesystem type is allowed.

## Consequences

Smoke tests pass `--data-dir` pointing at a temporary directory so they never touch a real user profile.
