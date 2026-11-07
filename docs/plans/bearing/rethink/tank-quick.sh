#!/bin/bash
# The toy tank parked at x2.5 with the lock, alone (a quick check between lock variants). TAG names the output.
cd /Users/robin/Projects/pixel-game-4-bearing/docs/plans/bearing/rethink
source /tmp/bb-wait.sh
gpuwait
env LOCK=1 ${LOCKX} SCALE=2.5 TANK_AT=175 TANK_SECS=${SECS:-30} TANK_TRACE=1 STATIONS=1 perl -e 'alarm shift; exec @ARGV' 900 /tmp/bearing-toy/target/release/examples/tanksand 0 > tank-x25-lock${TAG}.txt 2>&1
echo "exit $?"
