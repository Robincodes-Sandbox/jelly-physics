#!/bin/bash
# The spraymeasure sweep (pixel-game-4#179): gravel, sand and soil at the hose's normal step (6) and its top (23).
# tools/spray-sweep.sh <out dir>; one file a run. One GPU job at a time: source the wait first.
out=${1:-target/spray/now}; mkdir -p "$out"
source /tmp/bb-wait.sh
for m in gravel sand soil; do for st in 6 23; do
  gpuwait
  perl -e 'alarm shift; exec @ARGV' 400 target/release/examples/spraymeasure $m $st 300 > "$out/$m-$st.txt" 2>&1
done; done
