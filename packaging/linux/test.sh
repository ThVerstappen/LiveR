#!/bin/sh
# Run on a Debian 13 amd64 builder with desktop-file-utils installed.
set -eu
cd "$(dirname "$0")/../.."
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$PWD/target}"
root=$(mktemp -d)
trap 'rm -rf "$root"' EXIT

# A configured Cargo target moves the binary. Never ship a stale default build.
cargo new --quiet --bin --name liver --vcs none "$root/project"
mkdir -p "$root/project/packaging" "$root/target/release"
cp -R packaging/linux "$root/project/packaging/"
cp LICENSE THIRD_PARTY_NOTICES.md "$root/project/"
cp /usr/bin/true "$root/target/release/liver"
(
    cd "$root/project"
    cargo generate-lockfile --offline
    CARGO_TARGET_DIR="$root/target" CARGO_BUILD_TARGET=x86_64-unknown-linux-gnu packaging/linux/build.sh
    exe="$root/probe/usr/bin/liver"
    pkg="$root/target/liver_0.1.0_amd64.deb"
    dpkg-deb -x "$pkg" "$root/probe"
    cmp "$exe" "$root/target/x86_64-unknown-linux-gnu/release/liver"
    cp "$pkg" "$root/original.deb"
    if CARGO_TARGET_DIR="$root/target" packaging/linux/build.sh --from-elf "$exe" bad-hash; then
        echo 'Accepted an incorrect ELF digest' >&2
        exit 1
    fi
    cmp "$pkg" "$root/original.deb"
    CARGO_TARGET_DIR="$root/target" packaging/linux/build.sh --from-elf "$exe" "$(sha256sum < "$exe" | cut -d ' ' -f1)"
    cmp "$pkg" "$root/original.deb"
)

packaging/linux/build.sh "$@"
pkg="$CARGO_TARGET_DIR/liver_0.1.0_amd64.deb"
dpkg-deb --extract "$pkg" "$root/installed"
test "$(dpkg-deb -f "$pkg" Package)" = liver
test "$(dpkg-deb -f "$pkg" Version)" = 0.1.0
test "$(dpkg-deb -f "$pkg" Architecture)" = amd64
test -x "$root/installed/usr/bin/liver"
{ cat LICENSE; printf '\n'; cat THIRD_PARTY_NOTICES.md; } | cmp - "$root/installed/usr/share/doc/liver/copyright"
desktop="$root/installed/usr/share/applications/liver.desktop"
desktop-file-validate "$desktop"
test "$(sed -n 's/^Exec=//p' "$desktop")" = liver
test "$(find "$root/installed" ! -type d | wc -l)" -eq 3
dpkg-deb -c "$pkg" | awk '$2 != "root/root" { exit 1 }'
echo "PASS: $pkg"
