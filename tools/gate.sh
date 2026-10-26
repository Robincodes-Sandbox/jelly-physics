#!/bin/bash
# The gate (pixel-game-4#27, engine-design 10.4): what has to be green before a branch is pushed for merging. No CI
# service; this script is the gate. Each step prints what it ran and how long it took, and stops the gate on failure.
#   1. rustfmt --check (rustfmt.toml) on the crates in FORMATTED. jp-gpu and jp-harness are not in it yet: formatting
#      them is a commit of its own, made when no other branch is editing them; add them here then.
#   2. clippy over the workspace, every target, warnings denied; and jp-webgpu and jp-web for wasm32, the only target
#      their bindings build for.
#   3. cargo test --release --workspace.
# usage: tools/gate.sh [--quick]   (--quick skips the tests)
cd "$(dirname "$0")/.." || exit 1
export PATH="/opt/homebrew/opt/rustup/bin:$HOME/.cargo/bin:$PATH"
set -o pipefail
FORMATTED=(jp-base jp-materials jp-world jp-bodies jp-matter jp-sim jp-render jp-scene jp-play jp-character jp-web jp-webgpu)
log=target/gate.log
step() {
  local name=$1
  shift
  echo "gate: $name: $*"
  local t0=$SECONDS
  if ! "$@" >"$log" 2>&1; then
    tail -40 "$log"
    echo "gate: FAILED at $name after $((SECONDS - t0)) s; the whole log is $log"
    exit 1
  fi
  echo "gate: $name ok, $((SECONDS - t0)) s"
}
mkdir -p target
pkgs=()
for p in "${FORMATTED[@]}"; do pkgs+=(-p "$p"); done
step fmt cargo fmt "${pkgs[@]}" --check
step clippy cargo clippy --workspace --all-targets -- -D warnings
step clippy-wasm cargo clippy -p jp-webgpu -p jp-web --target wasm32-unknown-unknown -- -D warnings
if [ "$1" != "--quick" ]; then
  step test cargo test --release --workspace
  grep -E "^test result:" "$log" | awk '{p += $4; f += $6; i += $8} END {print "gate: tests: " p " passed, " f " failed, " i " ignored"}'
fi
echo "gate: green at $(git rev-parse --short HEAD)$(git diff --quiet HEAD -- crates data tools || echo ' with uncommitted changes')"
