#!/bin/bash
# Rethink, step 2: long holds at the game scale (x2.5). The plate example loaded by mass (steel, B 40 px) at 26 kPa
# (the flat plate) and 124 kPa (the block), 30 s; then the skid and the toy tank parked on sand (tanksand, from a
# temporary worktree with toyscale merged, /tmp/bearing-toy, for the toy tank's at_scale). Off and pass 9 (under).
cd /Users/robin/Projects/pixel-game-4-bearing
source /tmp/bb-wait.sh
O=docs/plans/bearing/rethink
for q in 26 124; do for n in ${RUNS:-off under}; do
  case $n in off) A="" ;; under) A="EARLY=1 UNDER=1" ;; early) A="EARLY=1" ;; esac
  gpuwait
  env $A SCALE=2.5 MASS=1 PLATE=steel B=40 DEPTH=100 STEPS=$q HOLD=30 SETTLE=3 perl -e 'alarm shift; exec @ARGV' 900 target/release/examples/plate /tmp/rethink-plate-$q-$n > $O/plate-x25-$q-$n.txt 2>&1
  echo "exit $? plate $q $n"; cp /tmp/rethink-plate-$q-$n/plate.csv $O/plate-x25-$q-$n.csv 2>/dev/null
done; done
for n in ${RUNS:-off under}; do
  case $n in off) A="" ;; under) A="EARLY=1 UNDER=1" ;; early) A="EARLY=1" ;; esac
  gpuwait
  env $A SCALE=2.5 SKID=8 TANK_AT=175 TANK_SECS=30 perl -e 'alarm shift; exec @ARGV' 900 target/release/examples/tanksand 0 > $O/skid-x25-$n.txt 2>&1
  echo "exit $? skid $n"
  gpuwait
  env $A SCALE=2.5 TANK_AT=175 TANK_SECS=30 TANK_TRACE=1 STATIONS=1 perl -e 'alarm shift; exec @ARGV' 900 /tmp/bearing-toy/target/release/examples/tanksand 0 > $O/tank-x25-$n.txt 2>&1
  echo "exit $? tank $n"
done
