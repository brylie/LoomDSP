#!/bin/sh
# Draws one patch picture for the library: a W by H (logical) part of the
# canvas at SCALE, centred on world point CX,CY at ZOOM, after the engine has
# run 200000 frames. Usage, from the repository root with kudelma-app on the path:
#   site/scripts/patch-picture.sh PATCH OUT W H SCALE ZOOM CX CY
# --screenshot does not run the engine, so this draws the whole window with
# --screenshot-window and crops the canvas out of it. The window is larger
# than the picture so the minimap in the canvas corner falls outside the crop.
# Needs bc, and sips (macOS) for the crop.
set -eu
P=$1 OUT=$2 W=$3 H=$4 SC=$5 Z=$6 CX=$7 CY=$8
# Margins right and below the picture, and the toolbar (40) and status bar (28).
MX=260 MY=220
WW=$((W + MX)) WH=$((H + MY + 68))
# The canvas centre sits MX/2, MY/2 right of and below the picture's centre.
CX2=$(echo "$CX + ($MX/2)/$Z" | bc -l)
CY2=$(echo "$CY + ($MY/2)/$Z" | bc -l)
T=$(mktemp -d)
kudelma-app "$P" --screenshot-window "$T/w.png" --size "${WW}x${WH}" --scale "$SC" \
  --zoom "$Z" --center "$CX2,$CY2" --frames 200000 >/dev/null 2>&1
PW=$(echo "$W*$SC" | bc | cut -d. -f1)
PH=$(echo "$H*$SC" | bc | cut -d. -f1)
TOP=$(echo "40*$SC" | bc | cut -d. -f1)
sips -c "$PH" "$PW" --cropOffset "$TOP" 0 "$T/w.png" --out "$OUT" >/dev/null
rm -r "$T"
