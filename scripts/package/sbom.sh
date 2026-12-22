#!/usr/bin/env bash
# Write a simple SPDX-like SBOM from cargo metadata.
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
cd "$ROOT"
OUT="${1:-$ROOT/dist/sbom.json}"
mkdir -p "$(dirname "$OUT")"
cargo metadata --locked --format-version 1 > "$OUT"
echo "sbom $OUT"
