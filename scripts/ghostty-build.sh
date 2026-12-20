#!/bin/sh
# Build libghostty for the app into build/ghostty. Usage: ghostty-build.sh [--source-only]
set -eu
cd "$(dirname "$0")/.."
root=$(pwd)
pin=ghostty/pin.json
patches=ghostty/patches
commit=$(jq -r .commit "$pin")
url=$(jq -r .url "$pin")
sha256=$(jq -r .sha256 "$pin")
version=$(jq -r .version "$pin")

key=$( (cat "$pin" "$patches/series" scripts/ghostty-build.sh; sed "s|^|$patches/|" "$patches/series" | xargs cat) |
    shasum -a 256 | cut -c1-16)
out=build/ghostty
if [ "${1-}" != --source-only ] && [ "$(cat "$out/.key" 2>/dev/null)" = "$key" ]; then
    echo "libghostty is up to date in $out"
    exit 0
fi

mkdir -p build
tarball="build/ghostty-$commit.tar.gz"
if [ ! -f "$tarball" ]; then
    curl --fail --silent --show-error --location --retry 3 --output "$tarball.part" "$url"
    mv "$tarball.part" "$tarball"
fi
echo "$sha256  $tarball" | shasum -a 256 --check --status || {
    echo "error: $tarball does not have the sha256 in $pin" >&2
    exit 1
}

source=build/ghostty-src
rm -rf "$source"
mkdir -p "$source"
tar -xzf "$tarball" -C "$source" --strip-components=1
while read -r patch; do
    /usr/bin/patch --silent --forward --fuzz=0 -p1 -d "$source" <"$patches/$patch" || {
        echo "error: $patch does not apply" >&2
        exit 1
    }
done <"$patches/series"
[ "${1-}" = --source-only ] && echo "patched source in $source" && exit 0

developer_dir=$(/usr/bin/xcode-select -p)
toolchain="$developer_dir/Toolchains/XcodeDefault.xctoolchain/usr/bin"
[ -d "$toolchain" ] || toolchain="$developer_dir/usr/bin" # the Command Line Tools have no toolchain folder
staging="$root/$out.staging"
rm -rf "$staging"
(
    cd "$source"
    DEVELOPER_DIR="$developer_dir" \
        SDKROOT=$(/usr/bin/xcrun --sdk macosx --show-sdk-path) \
        CC="$toolchain/clang" AR="$toolchain/ar" LD="$toolchain/ld" \
        PATH="$toolchain:/usr/bin:/bin:$PATH" \
        ZIG_GLOBAL_CACHE_DIR="$root/build/zig-global-cache" \
        ZIG_LOCAL_CACHE_DIR="$root/build/zig-local-cache" \
        zig build --prefix "$staging" \
        -Dversion-string="$version" \
        -Dapp-runtime=none \
        -Demit-xcframework=false \
        -Demit-macos-app=false \
        -Demit-docs=false \
        -Demit-bench=false \
        -Demit-webdata=false \
        -Demit-terminfo=true \
        -Demit-themes=false \
        -Di18n=false \
        -Dsentry=false \
        -Dtarget=aarch64-macos.13.0 \
        -Dcpu=apple_m1 \
        -Doptimize=ReleaseSmall \
        -Dstrip=true
)
[ -f "$staging/lib/libghostty-internal.a" ] || {
    echo "error: the Zig build did not make lib/libghostty-internal.a" >&2
    exit 1
}
echo "$key" >"$staging/.key"
rm -rf "$out"
mv "$staging" "$out"
ls -l "$out/lib/libghostty-internal.a"
