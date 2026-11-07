#!/bin/bash
# Rethink, the lock's gate: a punch over its capacity, steel 6 px wide at x1 (B 9 cm), 50 kPa by its own weight
# against Terzaghi's surface q_ult of about 25 kPa (0.5 gamma B Ngamma, Vesic, phi 33). It should sink until the
# embedment's gamma D Nq holds it, D about 6 cm (4 px), then stop. Lock and off, 20 s.
cd /Users/robin/Projects/pixel-game-4-bearing
source /tmp/bb-wait.sh
O=docs/plans/bearing/rethink
for n in ${RUNS:-lock off}; do
  case $n in off) A="" ;; lock) A="LOCK=1" ;; esac
  gpuwait
  env $A SCALE=1 MASS=1 PLATE=steel B=6 DEPTH=100 STEPS=${Q:-50} HOLD=20 SETTLE=3 perl -e 'alarm shift; exec @ARGV' 900 target/release/examples/plate /tmp/rethink-punch-$n > $O/punch-x1-$n.txt 2>&1
  echo "exit $? punch $n"; cp /tmp/rethink-punch-$n/plate.csv $O/punch-x1-$n.csv 2>/dev/null
done
