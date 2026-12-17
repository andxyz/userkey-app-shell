#!/bin/sh
# Check that an app is ready to share. Usage: bundle-check.sh <path to .app>
set -eu
app=$(cd "$1" && pwd)
cd "$(dirname "$0")/.."
licenses="$app/Contents/Resources/Licenses"
failed=0
fail() {
    echo "error: $1" >&2
    failed=1
}

if [ -d "$licenses" ]; then
    diff -rq -x .DS_Store -x userkey-app-shell.txt -x ghostty-themes.txt licenses "$licenses" &&
        cmp LICENSE "$licenses/userkey-app-shell.txt" &&
        cmp themes/LICENSE "$licenses/ghostty-themes.txt" ||
        fail "the license files are different from this repo; build the app again"
else
    fail "the app has no license files"
fi

for program in "$app"/Contents/MacOS/*; do
    symbols=$(nm "$program" | grep -c libintl || true)
    [ "$symbols" = 0 ] || fail "$symbols symbols of libintl, which is LGPL, are in the app"
    paths=$(strings -a "$program" | grep -cF "$HOME/" || true)
    [ "$paths" = 0 ] || fail "$paths strings in the app show your home folder; build it with mise exec"
done

codesign --verify --strict "$app" || fail "the signature is not valid"

[ "$failed" = 0 ] && echo "$1 has its licenses and shows no home folder"
