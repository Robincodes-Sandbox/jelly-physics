#!/bin/bash
# Serial GPU replay. Retain every pass, including the first bad frame.
# tools/check-depth.sh [viewer URL] [output directory] [passes]
set -euo pipefail
cd "$(dirname "$0")/.."
url=${1:-https://pixel-game-4.projects.localhost/b/feat-rendering/}
out=${2:-target/depth-visual}
passes=${3:-1}
[[ "$passes" =~ ^[1-9][0-9]*$ ]] || { echo 'Pass count must be a positive integer' >&2; exit 2; }
mkdir -p "$out"
run=$(mktemp -d "$out/replay.XXXXXXXX")
for ((i=1; i<=passes; i++)); do
  dest="$run/$i"
  echo "Depth pass $i of $passes · $dest/index.html"
  mkdir -p "$dest"
  node tools/depth-visual-check.mjs "$url" "$dest" | tee "$dest/visual.log"
  node tools/pour-depth-check.mjs "$url" "$dest" | tee "$dest/pours.log"
  printf '%s\n' '<p><a style="color:#ffe88f" href="pours.html">Compare equal pours</a></p>' >> "$dest/index.html"
  node tools/around-check.mjs "$url" | tee "$dest/around.log"
  node tools/depth-check.mjs "$url" | tee "$dest/depth.log"
done
echo "Depth checks passed · $run"
