#!/usr/bin/env bash
# Server archives, systemd unit, and Docker image metadata. No UI dependencies.
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
cd "$ROOT"
VERSION="$(python3 - <<'PY'
import tomllib, pathlib
print(tomllib.loads(pathlib.Path("Cargo.toml").read_text())["workspace"]["package"]["version"])
PY
)"
OUT="${OUT:-$ROOT/dist/server}"
mkdir -p "$OUT"
cargo build --release --locked -p ca-server
STAGE="$(mktemp -d)"
install -m 0755 target/release/ca-server "$STAGE/ca-server"
install -m 0644 deploy/ca-server.service "$STAGE/ca-server.service"
install -m 0644 deploy/Dockerfile "$STAGE/Dockerfile"
tar -C "$STAGE" -czf "$OUT/ca-server-${VERSION}-linux-x86_64.tar.gz" ca-server ca-server.service Dockerfile
(cd "$OUT" && sha256sum ./*.tar.gz > SHA256SUMS)
echo "server artifacts in $OUT"
