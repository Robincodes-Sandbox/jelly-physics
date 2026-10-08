#!/bin/bash
# The browser builds of the viewer: public/viewer/jp.wasm, single-threaded, stable Rust (ADR 0024);
# public/viewer/gpu/, the GPU solver on WebGPU behind wasm-bindgen's glue, stable (ADR 0032); and public/viewer/mt/,
# threaded, nightly with atomics and a shared memory, a rayon pool of web workers behind wasm-bindgen's glue. The
# viewer asks for WebGPU first, then takes the threaded CPU build when the page is cross-origin isolated.
# The current branch's notes from docs/branches.md go under the page (tools/branch-notes.py).
# usage: tools/build-web.sh [--single]
cd "$(dirname "$0")/.." || exit 1
export PATH="/opt/homebrew/opt/rustup/bin:$HOME/.cargo/bin:$PATH"
set -o pipefail
out=target/wasm32-unknown-unknown/release/jp_web.wasm
cargo build --release -p jp-web --target wasm32-unknown-unknown 2>&1 | grep -E "^(error|warning)" -A5
[ -f "$out" ] || exit 1
cp "$out" public/viewer/jp.wasm
gpu=target/wasm32-unknown-unknown/release/jp_webgpu.wasm
cargo build --release -p jp-webgpu --target wasm32-unknown-unknown 2>&1 | grep -E "^(error|warning)" -A5
[ -f "$gpu" ] || exit 1
rm -rf public/viewer/gpu
wasm-bindgen --target web --no-typescript --out-dir public/viewer/gpu "$gpu" || exit 1
if [ "$1" != "--single" ]; then
  # The linker exports what wasm-bindgen-rayon's workers need to set up their thread-local storage; without
  # --shared-memory and --import-memory the memory is not shared and postMessage fails to clone it.
  mt=target/mt/wasm32-unknown-unknown/release/jp_web.wasm
  RUSTFLAGS='-C target-feature=+atomics,+bulk-memory,+simd128 -C link-arg=--shared-memory -C link-arg=--max-memory=1073741824 -C link-arg=--import-memory -C link-arg=--export=__wasm_init_tls -C link-arg=--export=__tls_size -C link-arg=--export=__tls_align -C link-arg=--export=__tls_base' \
    cargo +nightly build -Z build-std=std,panic_abort --target wasm32-unknown-unknown -p jp-web --features threads \
    --release --target-dir target/mt 2>&1 | grep -E "^(error|warning)" -A5
  [ -f "$mt" ] || exit 1
  rm -rf public/viewer/mt
  wasm-bindgen --target web --no-typescript --out-dir public/viewer/mt "$mt" || exit 1
fi
echo "$(git rev-parse --short HEAD)$(git diff --quiet HEAD -- crates data || echo '+dirty') $(date +%s)" > public/viewer/build.txt
python3 tools/branch-notes.py "$(git branch --show-current)" public
