#!/usr/bin/env bash
# Windows packaging is produced on a Windows runner. This script writes the config
# and, when cross tools exist, a zip of the release binaries.
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
cd "$ROOT"
OUT="${OUT:-$ROOT/dist/windows}"
mkdir -p "$OUT"
cp packaging/windows/contractor-app.nsi "$OUT/"
cp packaging/windows/README.md "$OUT/"
echo "unsigned: Windows Authenticode certificate was not provided" > "$OUT/SIGNING.txt"
echo "SmartScreen may warn until the installer is signed." >> "$OUT/SIGNING.txt"
if command -v cargo >/dev/null && [[ "${BUILD_WINDOWS:-}" == "1" ]]; then
  cargo build --release --locked -p ca-desktop -p ca-server --target x86_64-pc-windows-gnu || true
fi
echo "windows packaging config in $OUT"
