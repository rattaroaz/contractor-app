#!/usr/bin/env bash
# W-03 standalone entry: fails if desktop UI modules write storage directly.
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
exec bash "$ROOT/scripts/check-deps.sh"
