#!/bin/bash
# Twelve evenly spaced decoded frames per video. Use the lengths of the actual captures.
set -euo pipefail
for device in desktop phone; do
  stem=docs/controls/shots/$1-$device
  duration=$(ffprobe -v error -show_entries format=duration -of csv=p=0 "$stem.webm")
  size='480:300'; layout=3x4
  if [[ "$device" = phone ]]; then size='195:422'; layout=6x2; fi
  ffmpeg -v error -y -i "$stem.webm" -vf "fps=12/$duration,scale=$size:flags=lanczos,tile=$layout:padding=4:color=0x282e38" -frames:v 1 "$stem-sheet.jpg"
done
