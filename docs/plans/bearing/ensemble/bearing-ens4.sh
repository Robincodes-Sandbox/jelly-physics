#!/bin/bash
# Ninth pass: bearing_early with bearing_early_under (early only where a body bears, off's schedule after the
# projection), the same five last-bit runs as passes 7-8.
cd /Users/robin/Projects/pixel-game-4-bearing
source /tmp/bb-wait.sh
mkdir -p /tmp/ens
C="bearing/plate granular/sand-repose granular/gravel-repose dense-foam/foam-heap"
J=(0.1499999761581421 0.14999999105930328 0.15000000596046448 0.15000002086162567 0.15000003576278687)
F=(0.04999999329447746 0.04999999701976776 0.05000000074505806 0.05000000447034836 0.05000000819563866)
for q in 0 1 2 3 4; do
  gpuwait
  perl -e 'alarm shift; exec @ARGV' 1500 target/release/jp cases $C --gpu --print --set matter.bearing_early=true --set matter.bearing_early_under=true --set matter.jam_speed_m_s=${J[$q]} --set matter.flip_relax_s=${F[$q]} > /tmp/ens/eunder-a$q.txt 2>&1
  git checkout -q tests/history/
  echo "done under a$q $(grep -cE '/gpu +(PASS|WRONG)' /tmp/ens/eunder-a$q.txt)"
done
echo ALLDONE
