#!/bin/bash
# Align the turns and jump on the two original Playwright recordings.
# Inputs are in seconds. Adjust after a new capture if startup times change.
set -euo pipefail
shots=docs/controls/shots
magick -size 1920x60 xc:'#131821' -font '/System/Library/Fonts/Supplemental/Arial Bold.ttf' \
  -pointsize 25 -fill '#f0f6ff' -annotate +32+40 'BEFORE    /    Full room' \
  -fill '#ffcb48' -annotate +992+40 'AFTER    /    Follow player' target/C3-title.png
ffmpeg -v error -y -i "$shots/C3before-follow.webm" -i "$shots/C3-follow.webm" -loop 1 -i target/C3-title.png \
  -filter_complex "
    [0:v]fps=25,scale=960:600,split[a][b];
    [1:v]fps=25,scale=960:600,split[c][d];
    [a]trim=start=1.00:duration=1.32,setpts=PTS-STARTPTS[l1];
    [c]trim=start=0.84:duration=1.32,setpts=PTS-STARTPTS[r1];
    [b]trim=start=4.36:duration=2.48,setpts=PTS-STARTPTS[l2];
    [d]trim=start=3.36:duration=2.48,setpts=PTS-STARTPTS[r2];
    [l1][r1]hstack[t];
    [l2][r2]hstack[j];
    [t][j]concat=n=2:v=1:a=0,setpts=2*PTS,fps=25[pair];
    [2:v][pair]vstack=shortest=1[out]" -map '[out]' -c:v libx264 -crf 16 -pix_fmt yuv420p \
  -movflags +faststart "$shots/C3-camera.mp4"
ffmpeg -v error -y -i "$shots/C3-camera.mp4" -vf 'fps=1,scale=960:330,tile=1x8:padding=4:color=0x282e38' \
  -frames:v 1 "$shots/C3-camera-sheet.jpg"
