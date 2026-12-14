#!/bin/bash
# Use the same rendered ticks as the review traces. Play at one third speed.
set -euo pipefail
shots=docs/controls/shots
font='/System/Library/Fonts/Supplemental/Arial Bold.ttf'
for scene in jump-5 sand heap dive; do
  case "$scene" in
    jump-5) label='5-tick tap';;
    sand) label='Wading';;
    heap) label='Sand heap';;
    dive) label='Diving';;
  esac
  magick -size 1280x54 xc:'#131821' -font "$font" -pointsize 22 -fill '#eef2ff' \
    -annotate +22+35 "F3    /    $label" -fill '#ffcb48' -annotate +662+35 "F4    /    $label" target/F4-title.png
  ffmpeg -v error -y -framerate 20 -i "target/F3-film-$scene-%d.png" -framerate 20 -i "target/F4-film-$scene-%d.png" -loop 1 -i target/F4-title.png \
    -filter_complex "[0:v][1:v]hstack,crop=640:132:0:128,scale=1280:264:flags=neighbor[body];[2:v]fps=20[head];[head][body]vstack=shortest=1[out]" \
    -map '[out]' -frames:v 112 -pix_fmt yuv420p -c:v libx264 -crf 16 "target/F4-$scene.mp4"
  ffmpeg -v error -y -i "target/F4-$scene.mp4" -vf "select='eq(n,12)+eq(n,23)+eq(n,40)+eq(n,55)+eq(n,88)',scale=700:-2,tile=1x5" -frames:v 1 "$shots/F4-$scene-sheet.jpg"
done
printf "file 'F4-%s.mp4'\n" jump-5 sand heap dive >target/F4-clips.txt
ffmpeg -v error -y -f concat -safe 0 -i target/F4-clips.txt -c copy -movflags +faststart "$shots/F4-movement.mp4"
magick montage -font "$font" "$shots"/{F3,F4}-review-fall-80-{18,21,24,27,33}.png -tile 5x2 -geometry +1+1 "$shots/F4-landing-sheet.png"
magick montage -font "$font" "$shots"/{F3,F4}-phone-hud-{start,hose}.png -tile 4x1 -geometry +3+0 -background '#111622' "$shots/F4-phone-size.png"
