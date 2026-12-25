#!/bin/sh
# export.sh [image...]   draws assets/ui/title/*.png again from the sources in this folder, all of them by default.
# Needs Chrome; set CHROME if it isn't in the usual macOS place, and OUT to write somewhere else.
set -e
cd "$(dirname "$0")"
CHROME=${CHROME:-"/Applications/Google Chrome.app/Contents/MacOS/Google Chrome"}
OUT=${OUT:-"$PWD/../../assets/ui/title"}
PROFILE=$(mktemp -d)
trap 'rm -rf "$PROFILE"' EXIT
mkdir -p "$OUT"
for name in ${*:-arrow logo three_d skrrrt hero panel_uh_oh panel_splat crash faceplant}; do
	"$CHROME" --headless=new --disable-gpu --user-data-dir="$PROFILE" --allow-file-access-from-files \
		--virtual-time-budget=10000 --dump-dom "file://$PWD/page.html#$name" 2>/dev/null |
		sed -n 's/.*<pre hidden="">PNG //p' | base64 -d >"$PROFILE/$name.png"
	[ -s "$PROFILE/$name.png" ] || { echo "$name: Chrome gave no image" >&2; exit 1; }
	mv "$PROFILE/$name.png" "$OUT/$name.png"
	echo "$name.png"
done
