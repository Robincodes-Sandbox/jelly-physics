#!/bin/bash
# Rethink, first step of (b): the bearing lock (LOCK=1, `matter.bearing_lock`) on its own, against off and pass 9
# (x25-long.sh, the x10 park outputs in ../tank). At x2.5: the plate by mass at 26 and 124 kPa held 30 s, the skid,
# the toy tank parked (/tmp/bearing-toy, tanksand-toy.patch plus the lock). At x10: the skid and the tank parked.
cd /Users/robin/Projects/pixel-game-4-bearing
source /tmp/bb-wait.sh
O=docs/plans/bearing/rethink
L="LOCK=1 ${LOCKX}"
T=${TAG}
for q in ${QS:-26 124}; do
  gpuwait
  env $L SCALE=2.5 MASS=1 PLATE=steel B=40 DEPTH=100 STEPS=$q HOLD=30 SETTLE=3 perl -e 'alarm shift; exec @ARGV' 900 target/release/examples/plate /tmp/rethink-plate-$q-lock$T > $O/plate-x25-$q-lock$T.txt 2>&1
  echo "exit $? plate $q"; cp /tmp/rethink-plate-$q-lock$T/plate.csv $O/plate-x25-$q-lock$T.csv 2>/dev/null
done
[ -n "$ONLY_PLATE" ] && exit 0
gpuwait
env $L SCALE=2.5 SKID=8 TANK_AT=175 TANK_SECS=30 perl -e 'alarm shift; exec @ARGV' 900 target/release/examples/tanksand 0 > $O/skid-x25-lock$T.txt 2>&1
echo "exit $? skid x2.5"
gpuwait
env $L SCALE=2.5 TANK_AT=175 TANK_SECS=30 TANK_TRACE=1 STATIONS=1 perl -e 'alarm shift; exec @ARGV' 900 /tmp/bearing-toy/target/release/examples/tanksand 0 > $O/tank-x25-lock$T.txt 2>&1
echo "exit $? tank x2.5"
gpuwait
env $L SKID=8 TANK_AT=175 TANK_SECS=30 perl -e 'alarm shift; exec @ARGV' 900 target/release/examples/tanksand 0 > $O/skid-x10-lock$T.txt 2>&1
echo "exit $? skid x10"
gpuwait
env $L TANK_AT=175 TANK_SECS=33 TANK_TRACE=1 STATIONS=1 perl -e 'alarm shift; exec @ARGV' 900 target/release/examples/tanksand 0 > $O/tank-x10-lock$T.txt 2>&1
echo "exit $? tank x10"
