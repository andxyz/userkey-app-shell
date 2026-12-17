#!/bin/sh
# Check that licenses/ is complete and matches what we build.
set -eu
cd "$(dirname "$0")/.."
new=$(mktemp -d)
trap 'rm -rf "$new"' EXIT

cargo deny --locked check licenses

crate=$(cargo metadata --locked --format-version 1 |
    jq -r '.packages[] | select(.name == "gpui-libghostty") | .manifest_path | rtrimstr("/Cargo.toml")')
built=$(jq -r .commit "$crate/upstream/ghostty.json")
noted=$(jq -r .ghostty_commit licenses/native.json)
if [ "$built" != "$noted" ]; then
    echo "error: we build Ghostty $built, but licenses/native.json is for $noted" >&2
    echo "Check the versions in native.json against the new build.zig.zon files, then run: mise run licenses" >&2
    exit 1
fi

# cargo-about uses template text for a crate without a license file, and reports no error
cargo about generate --locked --fail --format json -o "$new/about.json"
missing=$(jq -r --slurpfile native licenses/native.json '[$native[0].third_party[].name] as $known
    | .licenses[] | select(.source_path == null) | .used_by[].crate
    | select(.name | IN($known[]) | not) | "\(.name) \(.version)"' "$new/about.json")
if [ -n "$missing" ]; then
    echo "error: no license text for these crates; add them to about.toml:" >&2
    echo "$missing" >&2
    exit 1
fi
rm "$new/about.json"

scripts/licenses.sh "$new"
cp licenses/README.txt licenses/native.json "$new"
diff -rq -x .DS_Store licenses "$new" || {
    echo "error: licenses/ is out of date; run: mise run licenses" >&2
    exit 1
}
echo "licenses/ is complete and up to date"
