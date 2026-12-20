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
        [ -n "$urls" ] || continue # art with no license text: native.json gives its notice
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
    printf '\n\n==== %s ====\n\n' "$1"
    [ -z "$2" ] || printf '%s\n\n' "$2"
    [ ! -f "$3" ] || cat "$3"
}
parts() {
    printf 'userkey-app-shell\037MIT\037\037LICENSE\n'
    printf 'iTerm2-Color-Schemes\037MIT\037\037themes/LICENSE\n'
    jq -r --arg out "$out" '.third_party[]
        | [.name, (.license // ""), (.notice // ""), "\($out)/native/\(.name).txt"] | join("\u001f")' licenses/native.json
}
title() {
    if [ -n "$2" ]; then echo "$1 ($2)"; else echo "$1"; fi
}
{
    parts | while IFS=$(printf '\037') read -r name license notice file; do
        echo "• $(title "$name" "$license")"
    done
    parts | while IFS=$(printf '\037') read -r name license notice file; do
        section "$(title "$name" "$license")" "$notice" "$file"
    done
} >"$credits"
textutil -convert rtf -font Menlo -fontsize 10 -inputencoding UTF-8 -output "$out/Credits.rtf" "$credits"
