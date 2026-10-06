# 0024 Threads in the browser: wasm-bindgen-rayon, and simd128

Status: accepted, 2026-10-06. Extends 0021 (threads over fixed partitions) to the web build; amends 0006.

## Context

0021 threads the CPU solver with rayon over fixed partitions, so the result is the same on any thread count. The
browser can run the same pool if the module's memory is a SharedArrayBuffer shared with web workers: that needs
wasm atomics, a nightly std built with them, and a cross-origin isolated page.

## Decision

- **wasm-bindgen =0.2.129** and **wasm-bindgen-rayon =1.3.0** (feature `no-bundler`), optional, behind jp-web's
  `threads` feature. wasm-bindgen is the Rust wasm project's own JS binding generator, the base of nearly every Rust
  web crate; wasm-bindgen-rayon is Ingvar Stepanyan's (RReverser), the crate rayon's own README names for running
  its pool on web workers; it depends on little beyond rayon and wasm-bindgen. Pinned exactly: the CLI that generates the
  glue must be the same version (`wasm-bindgen --version` 0.2.129). jp-web re-exports `init_thread_pool`.
- The build is `tools/build-web.sh`: nightly, `-Z build-std=std,panic_abort`, `+atomics,+bulk-memory,+simd128`, and
  link args `--shared-memory --import-memory --max-memory=1073741824` plus the four TLS exports wasm-bindgen-rayon's
  workers call. Without the link args the memory is not shared and the first postMessage fails with
  "DataCloneError: #<Memory> could not be cloned". Output is `public/viewer/mt/` (glue, 2.2 MB module, worker
  snippet). The single-threaded `public/viewer/jp.wasm` stays: stable Rust, no glue, the fallback.
- viewer.js loads the threaded build when `self.crossOriginIsolated` and more than one thread is wanted
  (`?threads=n`, default min(4, hardwareConcurrency)), falling back to jp.wasm on any error. The status line says
  how many threads are running.
- Caddy serves pixel-game-4 with `Cross-Origin-Opener-Policy: same-origin` and `Cross-Origin-Embedder-Policy:
  require-corp`, a site block of its own ahead of the wildcard (/opt/homebrew/etc/Caddyfile). Caddy runs as root
  here: `caddy reload --config /opt/homebrew/etc/Caddyfile --adapter caddyfile` applies it, `brew services restart`
  does not. A deploy needs the same two headers.
- simd128 for both builds, in `.cargo/config.toml` for the single-threaded one (the threaded build's RUSTFLAGS
  replace that, so it names it again). Every current browser has had it since 2023 (Safari 16.4 the last).

## Determinism

The threaded wasm runs the same code as native with threads, so 0021's one-against-many test covers it.
simd128 leaves the hashes alone: `jp hash` and `node tools/wasm-hash.mjs` agree on scenes 0, 1 and 3 (e370c152128ebb07,
4d01010d5ab6340b, 615555d9aeb2d404 at 0.1 m, 200 ticks).

## Measured

- simd128: the heavy pour replayed in Node, 257 G to 233 G instructions (9 %), same hash.
- Threads in headless Chromium, `tools/viewer-bench.mjs heavy --threads n`, with the machine at a load of 8 to 14:
  1, 2 and 4 threads were within the noise of each other, before and after 0023 (mean ms a tick 6.0 to 9.0 on one
  thread, 7.1 to 7.7 on four, after). The pool works and is exact; a gain from it in the browser is not shown on
  this machine and needs a quiet one to measure.

## Consequences

- Two web builds to keep in step: `tools/build-web.sh` makes both, `tools/watch.sh` calls it.
- The threaded build is limited to 1 GiB of memory, set at link time.
