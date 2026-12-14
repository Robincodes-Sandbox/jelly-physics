#!/bin/bash
# Keep one screenshot pixel per CSS pixel for the phone comparison.
set -euo pipefail
cd docs/controls/shots
tag=$1
ffmpeg -v error -y -i S2-phone-hud-start.png -i "$tag-phone-hud-start.png" \
  -i S2-phone-hud-hose.png -i "$tag-phone-hud-hose.png" \
  -filter_complex "hstack=inputs=4" -frames:v 1 "$tag-phone-size.png"
for device in desktop phone; do
  for route in left right tap full; do
    if [[ "$device" == phone && ("$route" == tap || "$route" == full) ]]; then continue; fi
    files=()
    for build in F2 "$tag"; do
      for tick in 10 49 66 80 101 134; do
        files+=(-i "$build-route-$device-$route-$tick.png")
      done
    done
    ffmpeg -v error -y "${files[@]}" -filter_complex \
      "[0][1][2][3][4][5]hstack=inputs=6[top];[6][7][8][9][10][11]hstack=inputs=6[bottom];[top][bottom]vstack" \
      -frames:v 1 "$tag-$device-$route-sheet.png"
  done
done
args=()
for build in F2 "$tag"; do
  for tick in 66 101 119 134 175 205; do
    args+=(-i "$build-route-desktop-return-$tick.png")
  done
done
ffmpeg -v error -y "${args[@]}" -filter_complex \
  "[0][1][2][3][4][5]hstack=inputs=6[top];[6][7][8][9][10][11]hstack=inputs=6[bottom];[top][bottom]vstack" \
  -frames:v 1 "$tag-desktop-return-sheet.png"
duration=$(ffprobe -v error -show_entries format=duration -of csv=p=0 "$tag-compare.webm")
ffmpeg -v error -y -i "$tag-compare.webm" -vf "trim=start=1,setpts=PTS-STARTPTS,fps=12/($duration-1),scale=640:314,tile=2x6:padding=4:color=0x282e38" \
  -frames:v 1 "$tag-compare-sheet.jpg"
