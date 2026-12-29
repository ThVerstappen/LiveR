#!/bin/sh
# Debian 13 amd64. Requires Cargo, jq, native build dependencies and dpkg-dev.
set -eu
cd "$(dirname "$0")/../.."
if [ "$(dpkg --print-architecture)" != amd64 ]; then
    echo 'LiveR packages support Debian amd64 only.' >&2
    exit 1
fi
test -s THIRD_PARTY_NOTICES.md || { echo 'Missing THIRD_PARTY_NOTICES.md' >&2; exit 1; }
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$PWD/target}"
mkdir -p "$CARGO_TARGET_DIR"
id=$(cargo pkgid --locked -p liver)
version=${id##*[#@]}
work=$(mktemp -d "$CARGO_TARGET_DIR/.liver-deb.XXXXXX")
trap 'rm -rf "$work"' EXIT
cargo build --locked --release --bin liver --message-format=json-render-diagnostics > "$work/build.json"
exe=$(jq -ers --arg id "$id" '
    map(select(.reason == "compiler-artifact" and .package_id == $id
        and .target.name == "liver" and .target.kind == ["bin"]) | .executable)
    | if length == 1 then .[0] else error("expected one liver executable") end
' "$work/build.json")
objdump -f "$exe" | grep -q 'file format elf64-x86-64' || { echo 'Expected an amd64 Linux ELF' >&2; exit 1; }
root="$work/debian/liver"
install -Dm755 "$exe" "$root/usr/bin/liver"
install -Dm644 packaging/linux/liver.desktop "$root/usr/share/applications/liver.desktop"
install -Dm644 THIRD_PARTY_NOTICES.md "$root/usr/share/doc/liver/copyright"

# dpkg-shlibdeps reads Debian symbols files. dlopen libraries and plugins are explicit.
printf 'Source: liver\n' > "$work/debian/control"
mkdir "$root/DEBIAN"
deps=$(cd "$work" && dpkg-shlibdeps -O -edebian/liver/usr/bin/liver)
sed -e "s/@VERSION@/$version/" -e "s/@SHLIBS@/${deps#shlibs:Depends=}/" \
    packaging/linux/DEBIAN/control > "$root/DEBIAN/control"
export SOURCE_DATE_EPOCH="${SOURCE_DATE_EPOCH:-0}"
# Publish only a complete archive, even if the previous build is still in use.
package="$CARGO_TARGET_DIR/liver_${version}_amd64.deb"
dpkg-deb --root-owner-group --build "$root" "$work/liver.deb"
mv "$work/liver.deb" "$package"
echo "$package"
