#!/bin/bash
# The lock with no body: heaptrace HASH=1 (every particle's bits each half second) on the sand heap, off and LOCK=1.
cd /Users/robin/Projects/pixel-game-4-bearing
source /tmp/bb-wait.sh
O=docs/plans/bearing/rethink
for n in off lock; do
  case $n in off) A="" ;; lock) A="LOCK=1" ;; esac
  gpuwait
  env $A HASH=1 perl -e 'alarm shift; exec @ARGV' 900 target/release/examples/heaptrace granular/sand-repose 0 > $O/hash-$n.txt 2>&1
  echo "exit $? $n"
done
cmp $O/hash-off.txt $O/hash-lock.txt && echo "bit for bit"
