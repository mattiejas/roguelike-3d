#!/bin/sh
# Draws every SVG in this folder as a transparent PNG in assets/ui. Needs Google Chrome.
# usage: export.sh [name]...   e.g. export.sh heart clock
set -e
cd "$(dirname "$0")"
CHROME=${CHROME:-/Applications/Google Chrome.app/Contents/MacOS/Google Chrome}
UI=../../assets/ui
PROFILE=$(mktemp -d)
trap 'rm -rf "$PROFILE"' EXIT
mkdir -p $UI/hud $UI/items
[ $# -gt 0 ] || set -- $(basename -s .svg *.svg)
for name; do
	case $name in
		quick_trigger | chain_spark | sticky_bomb | volatile_heart) out=$UI/items/$name.png ;;
		*) out=$UI/hud/$name.png ;;
	esac
	# The first width and height in the file are the size of the picture
	size=$(sed -n 's/.*<svg.* width="\([0-9]*\)" height="\([0-9]*\)".*/\1,\2/p' $name.svg | head -1)
	"$CHROME" --headless=new --disable-gpu --user-data-dir="$PROFILE" --allow-file-access-from-files \
		--hide-scrollbars --force-device-scale-factor=1 --default-background-color=00000000 \
		--window-size=$size --screenshot="$PWD/$out" "file://$PWD/$name.svg" 2>/dev/null
	echo "$out $size"
done
