#!/bin/zsh
# One GPU part, pass or fail only (coordinator, 29 Dec): level 1 or 2, 35% memory free, 8 GB disk, 120 s at most, lock per part, waits up to 1800 s.
ok() {
  local p=$(sysctl -n kern.memorystatus_vm_pressure_level) f=$(memory_pressure -Q | awk '/free percentage/{gsub("%","");print $NF}') d=$(df -k /System/Volumes/Data | awk 'NR==2{printf "%.1f", $4/1048576}')
  print "level $p, memory free $f%, disk $d GB, $(date +%T)"
  [ "$p" -le 2 ] && [ "${f:-0}" -ge 35 ] && (( ${d:-0} > 8 ))
}
if [ "$1" = held ]; then shift; ok || exit 9
  "$@" & pid=$!
  ( for i in {1..120}; do sleep 1; kill -0 $pid 2>/dev/null || exit; [ "$(sysctl -n kern.memorystatus_vm_pressure_level)" = 4 ] && break; done; print "stopped: time or level 4"; kill $pid ) & w=$!
  wait $pid; r=$?; kill $w 2>/dev/null; exit $r
fi
end=$((SECONDS + 1800))
while (( SECONDS < end )); do
  if ok >/dev/null; then lockf -k -t $((end - SECONDS)) /tmp/liminal-chrome.lock $0 held "$@"; r=$?; [ $r = 9 -o $r = 75 ] || { print "part ended $r"; exit $r }; fi
  sleep 5
done
print "no slot in 1800 s"; exit 3
