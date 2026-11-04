#!/bin/zsh
# tools/astra-metrics.sh <ref> <out-dir>: the fixed demo set for the Astra perf and stability work, run on a /tmp
# worktree of <ref>, so pre-astra and any later commit are measured the same way. Writes the budget tables, the
# inspect series for the hose and lava scenarios, and the GPU case suite into <out-dir>.
export PATH="/opt/homebrew/opt/rustup/bin:$HOME/.cargo/bin:$PATH"
ref=$1; out=${2:A}; mkdir -p $out
wt=/tmp/astra-$ref; T=$HOME/Projects/pixel-game-4-heatlook/target
git -C $HOME/Projects/pixel-game-4 worktree remove --force $wt 2>/dev/null
git -C $HOME/Projects/pixel-game-4 worktree add -q --detach $wt $ref || exit 1
cd $wt
CARGO_TARGET_DIR=$T cargo build -q --release -p jp-harness --bin jp || exit 1
CARGO_TARGET_DIR=$T cargo build -q --release -p jp-harness --features gpu --example inspect || exit 1
{ uptime; ioreg -r -c IOAccelerator -d 1 -w0 | grep -o '"Device Utilization %"=[0-9]*'; git log --oneline -1; } > $out/machine.txt
$T/release/jp budget > $out/budget.txt 2>&1
$T/release/jp budget blasts --pixel 0.0075 > $out/budget-blasts.txt 2>&1
for sc in x-k1-hose-blast x-k1-hose-bursts k1-lava-sea x-draw-lava-sea; do
  VMAX_STOP=80 perl -e 'alarm shift; exec @ARGV' 600 $T/release/examples/inspect $sc > $out/inspect-$sc.txt 2>&1
  [ -d public/inspect/$sc ] && cp -R public/inspect/$sc $out/inspect-$sc
done
$T/release/jp cases --gpu > $out/cases-gpu.txt 2>&1
git checkout -q tests/history/cases.jsonl
{ uptime; ioreg -r -c IOAccelerator -d 1 -w0 | grep -o '"Device Utilization %"=[0-9]*'; } >> $out/machine.txt
cd /; git -C $HOME/Projects/pixel-game-4 worktree remove --force $wt
echo "metrics for $ref in $out"
