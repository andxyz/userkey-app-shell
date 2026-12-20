#!/bin/sh
# Write the files in licenses/ again. Usage: licenses.sh [output folder]
set -eu
cd "$(dirname "$0")/.."
out=${1:-licenses}
cache=build/ghostty-src/zig-pkg # what the Ghostty build compiles; `mise run ghostty_build` makes it
part=$(mktemp)
credits=$(mktemp)
trap 'rm -f "$part" "$credits"' EXIT

rm -rf "$out/native"
mkdir -p "$out/native"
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

section() {
    printf '\n\n================================================================================\n%s\n\n' "$1"
    cat "$2"
}
{
    cat licenses/README.txt
    section "userkey-app-shell" LICENSE
    section "Color themes, from iTerm2-Color-Schemes" themes/LICENSE
    for file in "$out"/native/*.txt; do
        section "$(basename "$file" .txt)" "$file"
    done
} >"$credits"
textutil -convert rtf -font Menlo -fontsize 10 -inputencoding UTF-8 -output "$out/Credits.rtf" "$credits"
