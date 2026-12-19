#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."

VERSION=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
ARCH=$(dpkg --print-architecture)
OUT="stash_${VERSION}_${ARCH}.deb"

cargo build --release

STAGE=$(mktemp -d)
chmod 755 "$STAGE"
mkdir -p \
  "$STAGE/DEBIAN" \
  "$STAGE/usr/bin" \
  "$STAGE/usr/share/applications" \
  "$STAGE/usr/share/icons/hicolor/scalable/apps" \
  "$STAGE/usr/share/doc/stash"

install -m 0755 target/release/stash "$STAGE/usr/bin/stash"
install -m 0644 packaging/stash.desktop "$STAGE/usr/share/applications/stash.desktop"
install -m 0644 packaging/stash.svg "$STAGE/usr/share/icons/hicolor/scalable/apps/stash.svg"
install -m 0644 README.md "$STAGE/usr/share/doc/stash/README.md"
sed -e "s/@VERSION@/${VERSION}/" -e "s/@ARCH@/${ARCH}/" packaging/control > "$STAGE/DEBIAN/control"

dpkg-deb --build --root-owner-group "$STAGE" "$OUT"
rm -rf "$STAGE"
echo "built $OUT"
