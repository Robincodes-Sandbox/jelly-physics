# Pore water, stages 1 and 2 (wetting branch)

Tickets: pixel-game-4#160 (parent), #182 (Darcy, waits on this), #139 (mud). Design: `docs/adr/draft-pore-water.md`.
Branch `wetting`, worktree `~/Projects/pixel-game-4-wetting`. Never merged to master from here.

## Status

Nothing built yet. Design settled (below); next is the material fields, then `pore.rs` + `pore.wgsl`.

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

(none yet)

## Known gaps

- Pore water is lost when a grain changes form (sand melting); pore water does not boil.
- relief.wgsl (3D look) is not darkened.
- The CPU sim has no S; needs a row in `docs/backport.md`.

## Next

1. Material fields: porosity, ψ_f, van Genuchten α, n, θr on granular rows, sourced; contract checks.
2. pore.rs + pore.wgsl, wired into `after_substeps`.
3. view.wgsl darkening + jp_render twin + parity test.
4. darcy example: F from pore units, Green-Ampt with suction at n = 0.43, mass balance with Σw, a drain case.
