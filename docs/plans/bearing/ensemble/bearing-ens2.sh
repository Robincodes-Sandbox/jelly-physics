#!/bin/bash
cd /Users/robin/Projects/pixel-game-4-bearing
source /tmp/bb-wait.sh
mkdir -p /tmp/ens
cp /tmp/ens-anchor/etrue-a2.txt /tmp/ens/etrue-a2.txt; cp /tmp/ens-anchor/efalse-a2.txt /tmp/ens/efalse-a2.txt
C="bearing/plate granular/sand-repose granular/gravel-repose dense-foam/foam-heap dense-foam/foam-floats-water flats/hose-underwater"
J=(0.1499999761581421 0.14999999105930328 0.15000000596046448 0.15000002086162567 0.15000003576278687)
F=(0.04999999329447746 0.04999999701976776 0.05000000074505806 0.05000000447034836 0.05000000819563866)
for e in true false; do for q in 0 1 3 4; do
  gpuwait
  perl -e 'alarm shift; exec @ARGV' 1500 target/release/jp cases $C --gpu --print --set matter.bearing_early=$e --set matter.jam_speed_m_s=${J[$q]} --set matter.flip_relax_s=${F[$q]} > /tmp/ens/e$e-a$q.txt 2>&1
  git checkout -q tests/history/
  echo "done e$e a$q $(grep -cE '/gpu +(PASS|WRONG)|^flats/[a-z-]+ +(PASS|WRONG)' /tmp/ens/e$e-a$q.txt)"
done; done
echo ALLDONE
