#!/bin/bash
# Run both touch orders and both independent releases in each camera mode.
set -euo pipefail
base=${1:?Workshop base URL required}
tag=${2:?output tag required}
shots=docs/controls/shots
for mode in full follow; do
  for down in move hose; do
    for up in move hose; do
      id="$tag-$mode-$down-$up"
      if [[ $base != --sheets-only ]]; then
        node tools/controls/touch.mjs "$base" "$id" "$mode" "$up" "$down"
      fi
      stem="$shots/$id-two-fingers"
      duration=$(ffprobe -v error -show_entries format=duration -of csv=p=0 "$stem.webm")
      ffmpeg -v error -y -i "$stem.webm" -vf "fps=6/$duration,scale=195:422:flags=lanczos,tile=6x1:padding=3:color=0x303746" -frames:v 1 "$stem-sheet.jpg"
    done
  done
done
node tools/controls/check.mjs "$tag" RELEASE
