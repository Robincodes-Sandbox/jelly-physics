#!/bin/bash
# Six comparable live hose runs; each waits for the GPU and is bounded. No raw frames retained.
set -eu
cd "$(dirname "$0")/.."
out=${1:-target/spray/now}
mkdir -p "$out"
# Keep the wait in this script: an inline shell containing another job's pattern can match itself.
gpuwait() { k=0; while [ "$k" -lt 2 ]; do
  if pgrep -f '^(\./)?target/release/jp |release/examples/(inspect|jitter|aabench|beamheat|spraymeasure)|tools/gate\.sh|node tools/(pad-check|viewer-check|layout-check|game-check|strip|guns-stills)\.mjs' >/dev/null; then k=0; else k=$((k+1)); fi
  sleep 10
done; }
for m in gravel sand soil; do
  for st in 6 23; do
    gpuwait
    perl -e 'alarm shift; exec @ARGV' 400 target/release/examples/spraymeasure "$m" "$st" 300 3 "$out" > "$out/$m-$st.txt" 2>&1
  done
done
