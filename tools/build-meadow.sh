#!/bin/bash
set -eu
cd "$(dirname "$0")/.."
export PATH="/opt/homebrew/opt/rustup/bin:$HOME/.cargo/bin:$PATH"
cargo build --release -p jp-webgpu --target wasm32-unknown-unknown
wasm-bindgen --target web --no-typescript --out-dir public/game/gpu target/wasm32-unknown-unknown/release/jp_webgpu.wasm
