#!/usr/bin/env bash
# Build Linux desktop and server artifacts: tarball, .deb, desktop entry.
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
cd "$ROOT"
VERSION="$(python3 - <<'PY'
import tomllib, pathlib
print(tomllib.loads(pathlib.Path("Cargo.toml").read_text())["workspace"]["package"]["version"])
PY
)"
OUT="${OUT:-$ROOT/dist/linux}"
mkdir -p "$OUT"
cargo build --release --locked -p ca-desktop -p ca-server

STAGE="$(mktemp -d)"
install -d "$STAGE/usr/bin" "$STAGE/usr/share/applications" "$STAGE/usr/share/icons/hicolor/256x256/apps" \
  "$STAGE/usr/share/doc/contractor-app" "$STAGE/usr/lib/contractor-app"
install -m 0755 target/release/contractor-app "$STAGE/usr/bin/contractor-app"
install -m 0755 target/release/ca-desktop "$STAGE/usr/bin/ca-desktop"
install -m 0755 target/release/ca-server "$STAGE/usr/bin/ca-server"
install -m 0644 packaging/linux/contractor-app.desktop "$STAGE/usr/share/applications/contractor-app.desktop"
install -m 0644 packaging/linux/contractor-app-backup.desktop "$STAGE/usr/share/applications/contractor-app-backup.desktop"
if [[ -f packaging/icons/contractor-app.png ]]; then
  install -m 0644 packaging/icons/contractor-app.png "$STAGE/usr/share/icons/hicolor/256x256/apps/contractor-app.png"
fi
install -m 0644 LICENSE-MIT "$STAGE/usr/share/doc/contractor-app/LICENSE-MIT"
install -m 0644 LICENSE-APACHE "$STAGE/usr/share/doc/contractor-app/LICENSE-APACHE"
install -m 0644 docs/third-party-licenses.md "$STAGE/usr/share/doc/contractor-app/third-party-licenses.md"

TAR="$OUT/contractor-app-${VERSION}-linux-x86_64.tar.gz"
tar -C "$STAGE" -czf "$TAR" usr

DEBROOT="$(mktemp -d)"
cp -a "$STAGE/." "$DEBROOT/"
install -d "$DEBROOT/DEBIAN"
cat > "$DEBROOT/DEBIAN/control" <<EOF
Package: contractor-app
Version: ${VERSION}
Section: office
Priority: optional
Architecture: amd64
Maintainer: Contractor App
Depends: libc6
Description: Local-first contractor production desktop and optional server
EOF
cat > "$DEBROOT/DEBIAN/prerm" <<'EOF'
#!/bin/sh
set -e
# User data under XDG directories is preserved on uninstall.
exit 0
EOF
chmod 0755 "$DEBROOT/DEBIAN/prerm"
DEB="$OUT/contractor-app_${VERSION}_amd64.deb"
dpkg-deb --build "$DEBROOT" "$DEB"

SERVER_TAR="$OUT/ca-server-${VERSION}-linux-x86_64.tar.gz"
SERVER_STAGE="$(mktemp -d)"
install -d "$SERVER_STAGE"
install -m 0755 target/release/ca-server "$SERVER_STAGE/ca-server"
install -m 0644 deploy/ca-server.service "$SERVER_STAGE/ca-server.service"
tar -C "$SERVER_STAGE" -czf "$SERVER_TAR" ca-server ca-server.service

(
  cd "$OUT"
  sha256sum ./*.tar.gz ./*.deb > SHA256SUMS
)
echo "linux artifacts in $OUT"
