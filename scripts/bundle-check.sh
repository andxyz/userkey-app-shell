#!/bin/sh
# Check that an app is ready to share. Usage: bundle-check.sh <path to .app>
set -eu
app=$(cd "$1" && pwd)
cd "$(dirname "$0")/.."
failed=0
fail() {
    echo "error: $1" >&2
    failed=1
}

personal=$(/usr/libexec/PlistBuddy -c 'Print :UserkeyAppShell:Personal' "$app/Contents/Info.plist" 2>/dev/null || echo false)
if [ "$personal" = true ]; then
    fail "this app was built with --personal; build it again without --personal to share it"
elif [ -f "$app/Contents/Resources/Credits.rtf" ]; then
    cmp -s licenses/Credits.rtf "$app/Contents/Resources/Credits.rtf" ||
        fail "the credits are different from this repo; build the app again"
else
    fail "the app has no Credits.rtf"
fi

for program in "$app"/Contents/MacOS/*; do
    symbols=$(nm "$program" 2>/dev/null | grep -c libintl || true)
    [ "$symbols" = 0 ] || fail "$symbols symbols of libintl, which is LGPL, are in the app"
    symbols=$(nm "$program" 2>/dev/null | grep -ciE 'glslang|spirv' || true)
    [ "$symbols" = 0 ] || fail "$symbols glslang or spirv-cross symbols are in the app; check ghostty/patches"
    paths=$(strings -a "$program" | grep -cF "$HOME/" || true)
    [ "$paths" = 0 ] || fail "$paths strings in the app show your home folder"
    echo "binary: $(stat -f%z "$program") bytes"
done
echo "bundle: $(du -sh "$app" | cut -f1)"

codesign --verify --strict "$app" || fail "the signature is not valid"

[ "$failed" = 0 ] && echo "$1 has its credits and shows no home folder"
