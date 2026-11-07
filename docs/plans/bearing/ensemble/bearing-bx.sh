#!/bin/bash
# Eleventh pass: bearing/plate (x1 and x10) with early + under on and the schedule experiment switches in JP_BX (a
# build with them; docs/plans/bearing.md, eleventh pass), over the five last-bit runs of passes 7-10 (2 unperturbed).
# usage: bearing-bx.sh name flags [q ...] [-- extra jp args]   e.g. bearing-bx.sh all-jam2 all,jam2 0 1 2 3 4
cd /Users/robin/Projects/pixel-game-4-bearing
source /tmp/bb-wait.sh
n=$1; f=$2; shift 2
qs=(); while [ $# -gt 0 ] && [ "$1" != "--" ]; do qs+=("$1"); shift; done; [ "$1" = "--" ] && shift
[ ${#qs[@]} -eq 0 ] && qs=(0 1 2 3 4)
J=(0.1499999761581421 0.14999999105930328 0.15000000596046448 0.15000002086162567 0.15000003576278687)
F=(0.04999999329447746 0.04999999701976776 0.05000000074505806 0.05000000447034836 0.05000000819563866)
for q in "${qs[@]}"; do
  out=docs/plans/bearing/ensemble/bx/$n-a$q.txt
  gpuwait
  JP_BX=$f perl -e 'alarm shift; exec @ARGV' 900 target/release/jp cases bearing/plate --gpu --print --set matter.bearing_early=true --set matter.bearing_early_under=true --set matter.jam_speed_m_s=${J[$q]} --set matter.flip_relax_s=${F[$q]} "$@" > $out 2>&1
  echo "$n a$q exit $?"
  git checkout -q tests/history/
done
