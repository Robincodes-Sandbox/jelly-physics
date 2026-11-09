# impulses: every edit rect a particle is in applies (pixel-game-4#315)

Branch `impulses` from master 0318d403.

## The finding

`pour.wgsl` `leave_count` takes the first edit rect holding a particle (`edit_at`) and applies that one alone. Every
edit of a tick shares the one list (`Live::erase`, `ERASE_RECTS` = 1024): erase (z 0), kick (1), scorch (2), impulse
(3). So:

- two impulse rects over the same grains give them the first one's change of speed and lose the rest;
- an impulse under an earlier scorch or kick is lost entirely, and a stain queued after a round's push never marks the
  pushed grains (impact.rs: `hand_over` pushes, then `stain` scorches the same pixels).

Who uses impulses: the vehicles' loose-ground reactions (scene/bodies.rs `react`, from bodies/loose.rs: the hull's
footprint patch and each loaded station's patch, a machine's wheels' patches), the figure's feet and its round
reaction (webgpu/character.rs, through the same `react`), and the rounds' pushes (play impact/push.rs `hand_over`
through `Matter::push`, one 1 px rect per pixel). Blasts use kicks (heave.rs), not impulses.

## Step 1: the test (fails before)

`crates/harness/tests/gpu_impulses.rs`: a sand bed, two impulse rects (0.4 and 0.6 m/s along x) overlapping over its
middle, a third (0.5) under a scorch rect. Before the fix, master 0318d403:

| part of the bed | grains | mean vx | owed |
|---|---|---|---|
| rect 1 alone | 400 | +0.400 | +0.400 |
| both | 400 | +0.400 | +1.000 |
| rect 2 alone | 400 | +0.600 | +0.600 |
| under the stain | 800 | +0.000 | +0.500 |

## Step 2: what is lost in practice (master, before the fix)

`crates/harness/examples/impulse_overlap.rs` (`tank|loader|bed`, `SCALE=k`, `OUT=rows.tsv`): the tankfield built as
starts.js builds it, natively on the GPU path, and every tick `Live::edit_overlap()` (gpu `live/overlap.rs`) on the rects
queued for the coming tick: the impulse rects, those with pixels an earlier rect covers, and the momentum on those pixels
(pixels x dv x rho s^3, a pixel-area estimate). bearing_lock off, as data/settings.toml. 16 s for the tanks (2 s
standing, then half throttle), 30 s for the Loader's dig (tanksand_scoop's phases).

| run | ticks with overlap | impulse rects (overlapping) | momentum given, N s | on overlapped px | worst tick |
|---|---|---|---|---|---|
| tank on the sand bed x2.5 | 764 / 960 | 2596 (1792) | 8345 | 97.8 (1.2%) | 35% |
| tank on the sand bed x10 | 655 / 960 | 2219 (1459) | 369824 | 5001 (1.4%) | 28% |
| tank west through the pit x2.5 | 108 / 960 | 411 (154) | 405 | 7.2 (1.8%) | 88% |
| tank west through the pit x10 | 238 / 960 | 930 (274) | 65084 | 747 (1.1%) | 92% |
| Loader dig x2.5 | 0 / 1800 | 625 (0) | 25 | 0 | 0 |
| Loader dig x10 | 0 / 1800 | 454 (0) | 5754 | 0 | 0 |

Every overlapped pixel was under another impulse rect: the hull's footprint patch (`footprint().under`, the whole
track's length) and a loaded station's patch under its wheel. The Loader's wheels' patches never meet. So the tank lost
about 1 to 2% of its tracks' reaction into the sand, up to 9/10 of it on a tick where the hull and stations bear
together; the figure (#300) lost the weight's whole share where its bed's and weight's rects overlapped. A second run of
the same drive differs by a few percent: the GPU's readback timing.

The seams panic seen along the way (pixel-game-4#318) came only from a first version of the example that never waited
for the readback, so the vehicles sank into the rock.

## Step 3: the fix, and what it costs

`leave_count` now walks every rect of the tick (the same `for i < ERASE_RECTS`, `break` at the count, behind the
bounds' early out) and applies each one holding the particle, in the order queued: a kick sets the velocity and drops
what came before it, cu and cv zeroed; an impulse adds its change of speed; the scorch level is the highest of them.
The result is bounded at IMPULSE_VMAX once, after the sum, if an impulse came after the last kick. `erased` is true
under any erase rect, not only the first rect. Same passes, same dispatch count; the rect cap stays 1024.

Frame cost, `crates/harness/examples/impulse_bench.rs`: 60 000 grains of sand at rest, 120 ticks x 3 rounds of each
case, the tick's wall time with the GPU waited on, median (p10, p90), ms. Cases: no rects; a tank's three (the
footprint and two stations over it); the tick's cap, 1024 one-pixel impulse rects strewn over the whole bed, so every
grain is inside the bounds and tests them all (the worst case, the same walk before the fix, as a grain in none
tested them all then too).

| case | before x2.5 | after x2.5 | before x10 | after x10 |
|---|---|---|---|---|
| none | 6.398 (5.587, 8.278) | 5.377 (5.219, 7.558) | 5.235 (5.134, 7.527) | 5.235 (5.180, 6.967) |
| a tank's three | 8.245 (7.218, 9.442) | 6.907 (6.676, 9.221) | 6.685 (6.614, 6.915) | 6.717 (6.621, 7.118) |
| 1024 strewn | 13.836 (12.298, 14.439) | 11.670 (11.542, 12.004) | 11.021 (10.976, 11.090) | 11.586 (11.512, 11.811) |

Load averages 2.6 before, 5 after; the x2.5 rows ran first and slower both times. No cost the bench can see: the
cases' spread between runs is larger than any difference.

## Step 4: gate and viewer

Gate green, 428 passed, 0 failed, 7 ignored (GPU tests in it, harness default features). No hash or band moved, so
nothing re-pinned. build-web: only gpu/jp_webgpu_bg.wasm changes (the shader is compiled into it).

Merged origin/master b8f160e0 (18 commits, the figure2 and ricochet merges among them) at 127db7f5; only the GPU wasm
conflicted and was rebuilt. Gate green there too, 429 passed, 0 failed, 7 ignored, nothing re-pinned. The three wasm
files on origin/impulses match /b/impulses/viewer/. viewer-check green.

figure2-check at x2.5, two runs each, the merged branch against master b8f160e0's committed viewer: 15/15 and 15/16
ok on both sides with the same misses on master itself (walking, the feet in the sand; the walk moving the sand; the
save while lying, and its get-up; K/L where the walk between K and L went under its 2 px). Nothing the fix adds.
Since ba5fe63c the figure sends its bed and weight shares as one reaction, so it no longer needs the rects to add;
callers may now send them apart.

## Status

- [x] test, failing before
- [x] what is lost in practice
- [x] the fix, frame cost before and after
- [x] gate, re-pins, viewer, checks
