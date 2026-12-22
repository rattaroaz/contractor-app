#!/usr/bin/env bash
# macOS bundle/dmg packaging. Unsigned unless Apple credentials are provided.
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
cd "$ROOT"
OUT="${OUT:-$ROOT/dist/macos}"
mkdir -p "$OUT/Contractor App.app/Contents/MacOS" "$OUT/Contractor App.app/Contents/Resources"
cp packaging/macos/Info.plist "$OUT/Contractor App.app/Contents/Info.plist"
echo "unsigned: Apple signing and notarization credentials were not provided" > "$OUT/SIGNING.txt"
echo "macos packaging config in $OUT"
