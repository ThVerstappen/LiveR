#!/bin/sh
# Run on a Debian 13 amd64 builder with desktop-file-utils installed.
set -eu
cd "$(dirname "$0")/../.."
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$PWD/target}"
if [ ! -x packaging/linux/build.sh ]; then
    echo 'Missing executable Debian builder' >&2
    exit 1
fi
packaging/linux/build.sh
pkg="$CARGO_TARGET_DIR/liver_0.1.0_amd64.deb"
root=$(mktemp -d)
trap 'rm -rf "$root"' EXIT
dpkg-deb --extract "$pkg" "$root"
test "$(dpkg-deb -f "$pkg" Package)" = liver
test "$(dpkg-deb -f "$pkg" Version)" = 0.1.0
test "$(dpkg-deb -f "$pkg" Architecture)" = amd64
test -x "$root/usr/bin/liver"
cmp "$root/usr/bin/liver" "$CARGO_TARGET_DIR/release/liver"
cmp "$root/usr/share/doc/liver/copyright" THIRD_PARTY_NOTICES.md
desktop="$root/usr/share/applications/liver.desktop"
desktop-file-validate "$desktop"
test "$(sed -n 's/^Exec=//p' "$desktop")" = liver
test "$(find "$root" ! -type d | wc -l)" -eq 3
dpkg-deb -c "$pkg" | awk '$2 != "root/root" { exit 1 }'
echo "PASS: $pkg"
