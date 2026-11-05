# Pore water, stages 1 and 2 (wetting branch)

Tickets: pixel-game-4#160 (parent), #182 (Darcy, waits on this), #139 (mud). Design: `docs/adr/draft-pore-water.md`.
Branch `wetting`, worktree `~/Projects/pixel-game-4-wetting`. Never merged to master from here.

## Status (5 Nov 2026)

Built and pushed: material fields (`crates/materials/src/pore.rs`, sand and soil rows in `data/materials.toml`),
the pass (`crates/gpu/src/pore.rs`, `shaders/pore.wgsl`, wired in `live/tick.rs` after heat), density from S,
the darker draw (view.wgsl `wetted`, jp_render `wet`, parity test `crates/render/tests/wet.rs`), and the darcy
example reading held water (`DARCY_DRY=1` strips `pore =` for before runs). Stage 2 drainage is in the column
pass but has no long drain case yet. Not yet run: gate.sh, web build, viewers, game-check, frame cost.

## Design

- **Where S lives.** Pore units in the low 24 bits of `State.w` on a grain particle (heat state buffer, always
  allocated). High 8 bits reserved for stage 5's pore fluid id. Readers of `w` checked: heat.wgsl `water_left`
  (solvents only), the boiling path (lv > 0 or burning only), dissolve (`w` on solute grains, i.e. salt, which has
  porosity 0 and is excluded). Grains do not boil, so `w` is free on every non-solute grain.
- **Units.** One liquid pixel's volume is U = 2^23 units. A grain holds up to n·U at S = 1 (n the porosity).
  Mass balance: liquid particle count·U + Σ held units is constant.
- **Pass.** New `crates/gpu/src/pore.rs` + `shaders/pore.wgsl`, once a tick in the live path
  (`live/tick.rs` `after_substeps`, after heat, before sleep). Kernels: zero, gather (per particle into cell
  words), column (one thread per column, fixed ceiling: Green-Ampt credit, tickets, drainage), apply (liquids
  claim tickets and retire through the leavers; grains claim drain then gain; d from S).
  `GpuMatter::step` (non-live) has no leavers, so the pass is live-only.
- **Absorption.** Green-Ampt per column, ΔF = sqrt(F² + 2KAΔt) + KΔt − F with A = (h0 + ψ_f)Δθ. Atomic claims
  `old = atomicSub(&budget, want); got = min(want, max(old, 0))`, no give-backs, so the total is exact.
- **Density.** d = d_base + θ·ρ_w/ρ_ref. friction.wgsl reads 1 + d, so it needs no change.
- **Draw.** factor = 0.5 + 0.5·exp(−c·θ): the half at saturation from Lekner and Dorf 1988, c a game choice.
  One Rust function in jp_render, a matching WGSL constant, and a parity test that reads the shader source.
- **Drainage.** Unit gradient, per grain cell above S_fc: move min(K(S)·dt, surplus, room below) down.
  K(S) is Mualem-van Genuchten. S_fc from Twarakavi et al. 2009 (to check).
- **Pore fluid in stage 1:** water only. Oils and the rest wait for stage 5, so pk-oil-sand is unchanged.

## Numbers

`cargo run --release -p jp-harness --example darcy -- <case>` (GPU, live path). F is pore water plus held water in
the bed box over the face; Green-Ampt with suction at n = 0.43, psi_f 0.0495 m.

| case | before (DARCY_DRY) | after | Green-Ampt | mass |
|---|---|---|---|---|
| water-down-20 | F 0 mm | F 28.88 mm, front 6 px | 28.93 mm (ratio 0.998) | exact (units) |
| water-pour-4 | F 0.5 mm | F 26.4 mm, front 12 px | 32.0 mm (ratio 0.825) | exact |
| water-pile-4 | liquid out 1706, sand out 1085 | liquid out 1319, sand out 885 | -- | exact |

water-down-20 series: 5 s 15 mm (GA 11.5), 10 s 15 (16), 20 s 22.5 (23), 30 s 28.9. Absorption comes a whole
particle per column at a time (7.5 mm steps). wet_theta falls 0.40 to 0.35 over 30 s as water drains down.

Flats (`jp cases flats/...`, live GPU):
- flats/gravel-summit PASS (back from stage 0's WRONG).
- flats/water-on-sleeping-island WRONG both sweeps: `water` (matter, liquid particles only) loses 1974 / 2731,
  level_left 56 against 62..66, level_right span 7 / 4 against 0..1. Cause: both seas soak into the dry island
  soil from t = 0. The measure counts liquid only, and the setup puts water over dry soil.
- flats/cross-grain-sub WRONG: back_soil last 5648 against 2600..4000 (was 3484); wet soil is heavier.

Stills: `~/Movies/jelly-wetting/{before,after}/` water-pour-4, water-pile-4, water-down-20 at 1, 10, 30 s (after
stills taken before the darkening landed; retake).

## Known gaps

- Pore water is lost when a grain changes form (sand melting); pore water does not boil.
- relief.wgsl (3D look) is not darkened.
- The CPU sim has no S; needs a row in `docs/backport.md`.

- water-pile-4 still drains the heap: wetted sand goes through the hole (held 512 px, only 115 in the bed box).
  Dry, no sand passes (pockets.md); the water takes the heap's strength through friction.wgsl's pore pressure,
  and liquid-majority cells have no friction law. Stage 4's capillary cohesion (Codex's `cohesion` branch) is the
  likely fix; faster absorption at the crater floor is the other lever.
- Heat is not handed over when a water particle is absorbed. `GpuMatter::step` does not run the pass.
- crates/materials/src/lib.rs was 605 lines before this branch (now ~611); gpu lib.rs 625 (now ~630).

## Next

1. Spawn submerged grains saturated (S = porosity where a setup places liquid water over them; the stage 6
   slider's spawn point, pour.wgsl:51 for pours) so seas made at t = 0 do not soak in; then make the `matter`
   measure for water count held units/U. Rerun flats/water-on-sleeping-island and flats/cross-grain-sub.
2. A drain case: a wetted sand column left alone, theta read every 10 s against K(theta) and theta_fc 0.067
   (expected range 0.05..0.15; physical drainage at this scale takes about an hour, so a long small run).
3. pk-oil-sand (`crates/harness/examples/inspect/plan.rs:145`): should be unchanged (oil is not a pore fluid).
4. gate.sh, build-web.sh, `tools/branch-viewers.sh wetting` from the main checkout, viewer-check, pad-check,
   game-check (known WRONGs walk, fire-recoil, blast-ground, pool), frame cost, retake stills.
