#!/bin/bash
# Rethink, step 2: the bearing cases at the game scale (x2.5) and the two old ones, off, pass 9 (early + under) and
# early everywhere, one unperturbed run each. Outputs beside this script.
cd /Users/robin/Projects/pixel-game-4-bearing
source /tmp/bb-wait.sh
O=docs/plans/bearing/rethink
C="bearing/plate-x2.5 bearing/block-x2.5 ${EXTRA}"
for n in ${RUNS:-off under early}; do
  case $n in off) A="" ;; under) A="--set matter.bearing_early=true --set matter.bearing_early_under=true" ;; early) A="--set matter.bearing_early=true" ;; *) A="$ARGS" ;; esac
  gpuwait
  perl -e 'alarm shift; exec @ARGV' 1500 target/release/jp cases $C --gpu --print $A $SET > $O/cases-$n${TAG}.txt 2>&1
  echo "exit $? $n"
  git checkout -q tests/history/
  grep -E '/gpu +(PASS|WRONG)|^  ' $O/cases-$n${TAG}.txt | head -20
done
