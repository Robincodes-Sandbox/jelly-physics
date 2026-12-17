#!/bin/bash
# Run the real browser with a scripted display clock, then judge every sample.
set -eu
cd "$(dirname "$0")/../.."
base="${1:-http://127.0.0.1:8796/b/feat-game-engine/game/}"
out="${2:-target/motion-lab}"
mkdir -p "$out"
for q in high low; do
  node tools/motion/capture.mjs "$base" "$out" after 144,60,uneven,30 640 "$q"
done
node tools/motion/check.mjs after "$out"
node tools/motion/comfort.mjs "$out/aim-after.json" "$out"
node tools/motion/comfort.mjs "$out/aspects.json" "$out" --sweep
for scenario in framing camera composition inputs toggles; do
  node tools/meadow-run.mjs "$scenario" "$base" "$out"
done
node tools/stress-lab/check.mjs
SETTLING_OUT="$out/settling" node tools/settling-lab/run.mjs
