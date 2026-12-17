#!/bin/sh
# Write the files in licenses/ again. Usage: licenses.sh [output folder]
set -eu
cd "$(dirname "$0")/.."
out=${1:-licenses}
cache="$HOME/Library/Caches/gpui-libghostty/zig-pkg" # what the Ghostty build compiles
part=$(mktemp)
trap 'rm -f "$part"' EXIT

rm -rf "$out/native"
mkdir -p "$out/native"
cargo about generate --locked --fail about.hbs -o "$part"
tr -d '\r' <"$part" >"$out/crates.txt" # git stores LF
textutil -convert txt -encoding UTF-8 -output "$out/rust-std.txt" \
    "$(rustc --print sysroot)/share/doc/rust/COPYRIGHT-library.html"

jq -r '.third_party[] | [.name, .zig_package // "-", .texts[]] | @tsv' licenses/native.json |
    while read -r name package urls; do
        for url in $urls; do
            curl --fail --silent --show-error --location --retry 3 --output "$part" "$url" || {
                echo "error: cannot get $url" >&2
                exit 1
            }
            if [ "$url" = "${urls%% *}" ] && [ -f "$cache/$package" ] && ! cmp -s "$part" "$cache/$package"; then
                echo "error: $url is different from the $name that we compile" >&2
                exit 1
            fi
            [ "$url" = "$urls" ] || printf '==== %s\n\n' "$url"
            tr -d '\r' <"$part"
            [ "$url" = "$urls" ] || printf '\n\n'
        done >"$out/native/$name.txt"
    done
