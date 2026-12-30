#!/bin/bash
# Build on Apple silicon. Only --notarize sends a disk image to Apple.
set -euo pipefail
export LC_ALL=C
fail() { echo "LiveR: $*" >&2; exit 1; }

[[ $# == 1 ]] || fail "usage: $0 --internal | --notarize"
case $1 in
    --internal)
        identity=-
        signature=(--timestamp=none)
        suffix=-internal
        ;;
    --notarize)
        identity=${LIVER_MAC_SIGN_IDENTITY:-}
        [[ $identity == "Developer ID Application: "?* ]] || fail "set LIVER_MAC_SIGN_IDENTITY to a Developer ID Application identity"
        [[ -n ${LIVER_NOTARY_PROFILE:-} ]] || fail "set LIVER_NOTARY_PROFILE to a notarytool Keychain profile"
        signature=(--timestamp --options runtime)
        suffix=
        ;;
    *) fail "usage: $0 --internal | --notarize" ;;
esac
[[ $(uname -s) == Darwin && $(uname -m) == arm64 ]] || fail "requires a native Apple silicon Mac"

cd "$(dirname "$0")/../.."
pkg=$PWD/packaging/macos
gst=${GST_ROOT:-/Library/Frameworks/GStreamer.framework/Versions/1.0}
gst=$(cd "$gst" && pwd -P)
export PKG_CONFIG_PATH="$gst/lib/pkgconfig"
export PKG_CONFIG_LIBDIR="$PKG_CONFIG_PATH"
export PATH="$gst/bin:$PATH"
pkg-config --exact-version=1.28.10 gstreamer-1.0 gstreamer-app-1.0 gstreamer-video-1.0 || fail "requires the GStreamer 1.28.10 universal build and runtime packages"
(cd "$gst" && shasum -a 256 -c "$pkg/runtime.sha256")
plutil -lint "$pkg/Info.plist"
version=$(plutil -extract CFBundleShortVersionString raw "$pkg/Info.plist")
grep -Fxq "version = \"$version\"" Cargo.toml || fail "Info.plist and Cargo.toml version mismatch"
MACOSX_DEPLOYMENT_TARGET=$(plutil -extract LSMinimumSystemVersion raw "$pkg/Info.plist")
export MACOSX_DEPLOYMENT_TARGET
export RUSTFLAGS="${RUSTFLAGS:-} -C link-arg=-Wl,-headerpad_max_install_names"
export CARGO_TARGET_DIR=${CARGO_TARGET_DIR:-$PWD/target}
target=aarch64-apple-darwin
cargo build --locked --release --bin liver --target "$target"

out="$(cd "$CARGO_TARGET_DIR" && pwd -P)/macos"
mkdir -p "$out"
work=$(mktemp -d "$out/.build.XXXXXX")
trap 'rm -rf "$work"' EXIT
app="$work/image/LiveR.app"
contents="$app/Contents"
mkdir -p "$contents"/{MacOS,Frameworks,PlugIns,Helpers,Resources}
cp "$pkg/Info.plist" "$contents/"
cp LICENSE THIRD_PARTY_NOTICES.md "$contents/Resources/"
cp "$CARGO_TARGET_DIR/$target/release/liver" "$contents/MacOS/liver"

while read -r _ source; do
    case $source in
        lib/gstreamer-1.0/*.dylib) directory=PlugIns ;;
        lib/*.dylib) directory=Frameworks ;;
        libexec/gstreamer-1.0/gst-plugin-scanner) directory=Helpers ;;
        *) fail "unexpected runtime file $source" ;;
    esac
    lipo "$gst/$source" -thin arm64 -output "$contents/$directory/${source##*/}"
done < "$pkg/runtime.sha256"

# Keep the upstream @rpath install names, but remove all SDK search paths.
rpaths() {
    otool -l "$1" | awk '$1=="cmd" {r=($2=="LC_RPATH")} r && $1=="path" {
        sub(/^[[:space:]]*path /,""); sub(/ \(offset [0-9]+\)$/,""); print
    }'
}
relocate() {
    local file=$1 old path dep deps
    local -a edits
    [[ $(lipo -archs "$file") =~ ^arm64[[:space:]]*$ ]] || fail "unexpected architecture in $file"
    old=$(rpaths "$file")
    if [[ -n $old || $file == "$contents/MacOS/liver" ]]; then
        edits=(-add_rpath @loader_path/../Frameworks)
        while IFS= read -r path; do
            if [[ -n $path ]]; then edits+=(-delete_rpath "$path"); fi
        done <<< "$old"
        install_name_tool "${edits[@]}" "$file"
        [[ $(rpaths "$file") == @loader_path/../Frameworks ]] || fail "unexpected runpath in $file"
    fi
    deps=$(otool -L "$file" | awk 'NR>1 {sub(/^[[:space:]]+/,""); sub(/ \(compatibility version .*/,""); print}')
    while IFS= read -r dep; do
        case $dep in
            /usr/lib/*|/System/Library/*|"@rpath/${file##*/}") ;;
            @rpath/*/*) fail "unexpected dependency $dep in $file" ;;
            @rpath/*.dylib) [[ -f "$contents/Frameworks/${dep#@rpath/}" ]] || fail "missing $dep in $file" ;;
            *) fail "unexpected dependency $dep in $file" ;;
        esac
    done <<< "$deps"
}
sign_code() {
    codesign --force --sign "$identity" "${signature[@]}" "$1"
    codesign --verify --strict "$1"
}

# Probe with the same private libraries, scanner and registry isolation as LiveR.
probe="$contents/Helpers/gst-inspect-1.0"
lipo "$gst/bin/gst-inspect-1.0" -thin arm64 -output "$probe"
for file in "$contents"/{Frameworks,PlugIns,Helpers}/*; do
    relocate "$file"
    sign_code "$file"
done
relocate "$contents/MacOS/liver"
(
    export GST_PLUGIN_SYSTEM_PATH_1_0="$contents/PlugIns" GST_PLUGIN_PATH_1_0=
    export GST_PLUGIN_SCANNER_1_0="$contents/Helpers/gst-plugin-scanner"
    export GST_REGISTRY_1_0="$work/registry.bin" ORC_CODE=backup
    for factory in filesrc qtdemux h264parse vtdec_hw videoconvert appsink; do
        "$probe" "$factory" >/dev/null || fail "could not load bundled $factory"
    done
)
rm "$probe"
sign_code "$app"
codesign --verify --deep --strict --verbose=2 "$app"

name="LiveR-$version-arm64$suffix.dmg"
dmg="$work/$name"
ln -s /Applications "$work/image/Applications"
hdiutil create -srcfolder "$work/image" -volname LiveR -fs HFS+ -format UDZO "$dmg"
if [[ $1 == --notarize ]]; then
    codesign --force --sign "$identity" --timestamp "$dmg"
    codesign --verify --strict "$dmg"
    xcrun notarytool submit "$dmg" --keychain-profile "$LIVER_NOTARY_PROFILE" --wait --output-format plist > "$work/notary.plist"
    plutil -p "$work/notary.plist"
    [[ $(plutil -extract status raw "$work/notary.plist") == Accepted ]] || fail "Apple did not accept this disk image"
    xcrun stapler staple "$dmg"
    xcrun stapler validate "$dmg"
    spctl --assess --type open --context context:primary-signature --verbose=2 "$dmg"
else
    echo "Local ad-hoc build only. No Developer ID, Hardened Runtime, secure timestamp or notarization." >&2
fi
hdiutil verify "$dmg"
mv -f "$dmg" "$out/$name"
shasum -a 256 "$out/$name"
wc -c "$out/$name"
