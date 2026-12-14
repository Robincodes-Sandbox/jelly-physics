#!/bin/bash
set -euo pipefail
shots=docs/controls/shots
font='/System/Library/Fonts/Supplemental/Arial Bold.ttf'
for tag in C4before C4;do
  magick "$shots/$tag-many.png" -crop 139x32+263+125 +repage -scale 600% "target/$tag-detail.png"
done
magick montage -font "$font" -background '#111620' -fill white -pointsize 17 \
  -label 'Before' target/C4before-detail.png -label 'After' target/C4-detail.png \
  -tile 1x2 -geometry +6+6 "$shots/C4-shelf.png"
magick montage -font "$font" -background '#111620' -fill white -pointsize 16 \
  -label 'Before' "$shots"/C4before-many-{35,65,145,265,385,505}.png \
  -label 'After' "$shots"/C4-many-{35,65,145,265,385,505}.png \
  -tile 3x4 -geometry +3+3 "$shots/C4-packing-sheet.jpg"
