# Windows installer

The NSIS script installs `contractor-app.exe` and `ca-server.exe`, creates a Start menu shortcut, and preserves `%APPDATA%\contractor-app` on uninstall.

Builds in this environment are unsigned. SmartScreen may warn until the owner provides an Authenticode certificate.
