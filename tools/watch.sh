#!/bin/bash
# Rebuilds the web viewer whenever source or data changes; the open page sees public/viewer/build.txt change and
# reloads itself. With --report, also re-runs `jp report` and the report page reloads the same way.
# usage: tools/watch.sh [--report]
cd "$(dirname "$0")/.." || exit 1
export PATH="/opt/homebrew/opt/rustup/bin:$HOME/.cargo/bin:$PATH"
stamp=$(mktemp)
build() {
  echo "$(date +%T) building"
  if cargo build --release -p jp-web --target wasm32-unknown-unknown 2>&1 | grep -E "^(error|warning: unused)" -A5; then :; fi
  if [ -f target/wasm32-unknown-unknown/release/jp_web.wasm ] && [ target/wasm32-unknown-unknown/release/jp_web.wasm -nt "$stamp" ]; then
    cp target/wasm32-unknown-unknown/release/jp_web.wasm public/viewer/jp.wasm
    echo "$(git rev-parse --short HEAD)$(git diff --quiet HEAD -- crates data || echo '+dirty') $(date +%s)" > public/viewer/build.txt
    echo "$(date +%T) viewer live"
    if [ "$1" = "--report" ]; then
      cargo build --release -p jp-harness 2>&1 | grep -E "^error" -A5
      ./target/release/jp report > /tmp/jp-watch-report.log 2>&1
      date +%s > public/report/build.txt
      grep -cE "^WRONG" /tmp/jp-watch-report.log | xargs echo "$(date +%T) report live, WRONG bands:"
    fi
  else
    echo "$(date +%T) build failed; waiting for the next change"
  fi
}
touch -t 200001010000 "$stamp"
build "$1"
touch "$stamp"
while true; do
  if [ -n "$(find crates data public/viewer/viewer.js -newer "$stamp" -type f -print -quit)" ]; then
    touch "$stamp"
    sleep 0.3
    build "$1"
  fi
  sleep 1
done
