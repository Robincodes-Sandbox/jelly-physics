# 0021 Threads over fixed partitions: rayon, one result for any thread count

Status: accepted, 2026-10-06. Amends 0004 (determinism) and 0008 (performance, the structural step "native threads
over fixed partitions"). Brief 10.

## Context

Robin's order is speed, then look, then accuracy (ADR 0018). The CPU solver ran on one thread. The literature pass
(`docs/research/2026-10-06-literature.md`, Speed) put threads first: native, and in the browser through
wasm-bindgen-rayon. ADR 0004 holds: the CPU reference has no thread-count dependence, native and wasm hashes match.

## Decision

**rayon `=1.12.0`**, behind `jp-base`'s `threads` feature (on by default in `jp-harness`, off in `jp-web` unless its
own threads build asks for it). Established (the Rust ecosystem's standard data-parallel library, many maintainers,
regular releases), no unsafe API exposed to us, and the only threading library wasm-bindgen-rayon serves. Every use
goes through `jp_base::par`, so the solver never names rayon.

**The rule:** work is cut into jobs whose number and contents depend on the data alone (rows of the grid, particle
index ranges), never on the thread count. Jobs run in any order on any thread; reductions fold the jobs' partials in
job order. The serial build runs the same jobs in order, so `threads` on or off, 1 thread or 10, the bits are the
same. No float atomics, no work-stealing-dependent sums.

Pass by pass:

- **Per-item passes**, bit-identical to the serial code: grid-to-particle and advection (2,048 particles a job), the
  multigrid's Jacobi sweeps, residual, restrict and prolong, and the conjugate-gradient vector updates (bands of 16
  grid rows), the residual's max (max is exact in any order).
- **Friction** (ADR 0020), bit-identical to the serial index-order Gauss-Seidel: the stress rows are cut into bands
  of 4 corner rows. A band touches faces of its own rows and one row either side, so band b's sweep t needs only band
  b - 1's sweep t and band b + 1's sweep t - 1. `par::wavefront` runs bands on those two waits (claimed in wave order
  2t + b, so the earliest unfinished task can always go; a worker spins, then yields). Row building runs a band a job.
- **Scatter** (particle to grid), a new fixed order: particles are binned by cell row into bands of 8 rows (a stable
  counting sort). A particle writes u rows r - 1 to r + 1 and v rows r - 1 to r + 2, so bands two apart are disjoint:
  even bands scatter in parallel, then odd ones, u and v as separate jobs. A face's sum is (its even band's
  particles in index order) then (its odd band's).
- **Dot products**, a new fixed order: f64 partials per band of 16 rows, folded in band order.
- **Small work stays serial** below fixed sizes (32,768 active cells for a multigrid level, 4,096 stress rows): the
  waits cost more than they save there. The threshold picks where jobs run, never what they compute.
- **The matter step runs on a pool worker** (`par::install`), so its loops are pushed to that worker's own queue
  rather than each injected from outside the pool and waited for. Without this every loop was slower threaded.
- One exact saving found on the way: the pressure and the correction solves share one multigrid hierarchy (built
  once a substep, not twice).

The scatter and dot orders changed the reference hashes once, in this commit; friction and every per-item pass keep
the serial bits.

## Verification

`crates/harness/tests/threads.rs`: the dam break at scale 5 (230k particles, every solver path over its threshold)
and the 1.5 cm sandbox with sand, gravel and water pours (friction wavefront, banded scatter) give the same hash on
every tick on 1, 3 and 8 threads. Removing the wavefront's left-neighbour wait makes the sandbox test fail at once.
The run-twice test (0004) and native = wasm (`tools/wasm-hash.mjs`) still hold.

## Measured

Back to back on the M5 (4 performance and 6 efficiency cores) with other sessions running (load 5 to 8); spread
between repeats is up to 30 %, so each figure is the best of three. ms a tick, `RAYON_NUM_THREADS` set per run.

| run | 1 thread | 4 | 10 | hash, every count |
|---|---|---|---|---|
| `jp bench 2.33 40`, 50k particles | 10.17 | 6.51 | 6.75 | b204a87fa81d844e |
| `jp bench 5 40`, 230k particles | 53.53 | 33.59 | 44.50 | 653075cf00d6b81b |
| `jp bench sandbox sand,gravel,water 5`, second 5 | 45.84 | 32.04 | 57.25 | |
| `jp bench sandbox gravel,water 5`, second 5 | 31.63 | 23.65 | 27.71 | |

Ten threads lose to four: the efficiency cores and the loaded machine stall the friction wavefront, whose bands
wait on their neighbours. The thread count is free to choose (the bits do not depend on it), so the pool size is a
tuning knob, not a correctness one.

## Consequences

- What threads buy is bounded by what stays serial and by memory bandwidth: the pressure solve is a few dozen short
  memory-bound sweeps a substep, and at the sandbox's size (10k matter cells) it is below the threshold. The bigger
  wins at sandbox size are structural (simulate coarser than we draw, settle more), not more threads.
- `RAYON_NUM_THREADS=1` is the serial reference for timing.
- A new solver pass is either per item, or banded with its dependency stated in its module doc, and runs through
  `jp_base::par`. A pass that cannot meet that stays serial.
