#!/bin/bash
# Rethink: the toy tank parked at x2.5 with its suspension made stiff (BOUNCE_HZ, DAMP; temp tanksand in
# /tmp/bearing-toy, patch in tanksand-toy.patch), to tell the stations' articulation from the bearing law.
cd /Users/robin/Projects/pixel-game-4-bearing/docs/plans/bearing/rethink
source /tmp/bb-wait.sh
for n in ${RUNS:-under off}; do
  case $n in off) A="" ;; under) A="EARLY=1 UNDER=1" ;; esac
  gpuwait
  env $A SCALE=2.5 TANK_AT=175 TANK_SECS=${SECS:-15} TANK_TRACE=1 STATIONS=1 BOUNCE_HZ=${HZ:-20} DAMP=${DAMP:-1} perl -e 'alarm shift; exec @ARGV' 600 /tmp/bearing-toy/target/release/examples/tanksand 0 > tank-x25-stiff${TAG}-$n.txt 2>&1
  echo "exit $? $n"
done
