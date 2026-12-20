#!/bin/sh
# Check that licenses/ is complete and matches what we build.
set -eu
cd "$(dirname "$0")/.."
new=$(mktemp -d)
trap 'rm -rf "$new"' EXIT

built=$(jq -r .commit ghostty/pin.json)
noted=$(jq -r .ghostty_commit licenses/native.json)
if [ "$built" != "$noted" ]; then
    echo "error: we build Ghostty $built, but licenses/native.json is for $noted" >&2
    echo "Check the versions in native.json against the new build.zig.zon files, then run: mise run licenses" >&2
    exit 1
fi

scripts/licenses.sh "$new"
cp licenses/README.txt licenses/native.json "$new"
diff -rq -x .DS_Store licenses "$new" || {
    echo "error: licenses/ is out of date; run: mise run licenses" >&2
    exit 1
}
echo "licenses/ is complete and up to date"
