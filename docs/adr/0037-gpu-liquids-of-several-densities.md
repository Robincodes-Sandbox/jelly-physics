# 0037 Liquids of several densities on the GPU

Status: accepted, 2026-10-07. ADR 0032 step 2 for the thin liquids; ADR 0034's GPU list item 2 without the viscous
ones. Under ADR 0035, it lands on the GPU path only, and the CPU already has all of it.

## Context

The GPU solver took one liquid of one density and refused anything else. Brine (1100 kg/m3) and oil (830 kg/m3) are
thin enough that the CPU solves no viscosity for them (below `viscosity_min_pa_s`). What they need on top of water
is the CPU's density-weighted projection (`project.rs` `face_rho`), the slip through mixed cells (`slip.rs`), and a
picture that draws each liquid in its own colours. Crude and lava also need an implicit viscosity solve, and they wait
for it. ADR 0036 needs the same weighted projection for bodies: a body is a very dense region.

## Decision

**Particles carry their material and density.** `Part` gains `m` (the material id) and `d = rho/rho_ref - 1`,
which makes it 40 bytes. `rho_ref` is water's density, or the first thin liquid's if the table has no water.
`crates/gpu/src/liquids.rs` decides which materials the GPU takes. Everything else is refused at build, and the pour
and place skip it. Input material 0 means the reference.

**The scatter is mass-weighted, as the CPU's.** `p2g` adds the weight by volume, the momentum by mass,
`wt (1 + d) (v + C r)`, and a third section holding the density excess `wt d`, all in fixed point. Each cell gets
`sum d` and an OR of `1 << m`. A face's velocity is `M / (W + D)`.

**Face weights.** `mix.wgsl` `weights` turns those sums into `wf = rho_ref / rho_face` by `face_rho`'s rule:
- with a particle weight over a twentieth of one particle's, `1 + D/W`;
- otherwise the mean of the two cells' densities when both hold matter;
- otherwise the one that does;
- 1 when neither does.

The fine coefficients use `wf`. CG binds those coefficients in place of the cell kinds, and its Laplacian sums the
weighted neighbours in the unit Laplacian's order. The gradient is `vel -= wf (phi_b - phi_a)`. The correction solve
uses the same weights. The coarse levels restrict the fine coefficients, as before.

**Slip.** `mix.wgsl` `mixed` stores the mean relative density of each MATTER cell that holds more than one material.
G2P adds the terminal speed `sqrt(4/3 g s |dr| / (cd rf))` to the vertical displacement before the quarter-cell cap,
with `dr = 1 + d - rf`, so the denser particle sinks. It moves the position only, as the CPU's does. The CPU's Stokes
cap is left out because it never binds here: about 20 m/s against 0.2 m/s for these three. Crude and lava will need it.

**Picture.** The look holds, per material id, a drop colour and a depth ramp, padded to the longest ramp. A tag
buffer keeps, per pixel, the highest `(index + 1) << 5 | m` to splat on it and the highest to fall in it as a drop.
That is the CPU renderer's last-particle-wins rule, and it is deterministic. The column kernel carries the material
down the column as `jp_render` does. A new `drops` kernel paints the drops.

**Bindings.** The weights and the mixed cells are a module of their own (`mix.wgsl`), which keeps every module under
ten storage buffers. That costs three dispatches a substep: 746 becomes 749.

## Checks

- `tests/gpu_liquids.rs`. A 60 by 30 px block in an 80 px tank at 1.5 cm, the GPU's mean height against the CPU's
  each second, within 3 px at 2 s and 10 s:

  | block | GPU 1 s, 3 s, 5 s, 10 s | CPU at the same times |
  |---|---|---|
  | oil at the floor | 27.8, 62.7, 75.6, 77.0 px | 27.9, 62.2, 75.3, 76.9 px |
  | brine at the surface | 56.4, 28.7, 9.3, 6.1 px | 56.5, 29.0, 9.5, 6.0 px |

  No particle is lost.
- Water alone weighs exactly 1 on every face. A probe that set any face with `wf != 1` to 50 m/s left the dam break
  unchanged. The bits did change: fast math compiled the old gradient differently (`docs/learnings/gpu-bits.md`).
  The dam break bands moved in the third decimal, front 1.605 to 1.592 sqrt(gH).
- The picture still matches `jp_render` in 0 pixels on all seven starts (`gpu_picture.rs`).
- `gpu_ground.rs` and `gpu_level.rs` are green.
- `jp bench --gpu 2.33 300` gives 3.30 to 3.35 ms a substep before and after, on a busy machine.

A flat interface laid on a cell boundary does not overturn on either path. It is an exact unstable equilibrium, and
nothing seeds it, so the cases use a block.

## CPU backport (ADR 0035)

None needed: the CPU path had all of this first (`project.rs`, `slip.rs`, `jp_render`). The GPU follows it, and
the test holds the two together.

## Later

- Crude and lava: implicit viscosity on the GPU (a weighted CG per velocity component, as `viscosity.rs`), and the
  Stokes cap on slip. After warm start.
- The `cell` mask has room for 31 materials. The tag keeps 5 bits of material, so ids over 31 share a slot.
  Amended 4 Nov 2026 (pixel-game-4#129): ids are 1-based, so bromine (32) was the first to share foam's slot (31) and vanish.
  The GPU now holds 6 bits of id (`taken.rs` `MATERIAL_BITS`): the tag is `(index + 1) << 6 | m`, the liquid flag bits 14 to 19
  (`FALLING` moved to bit 20), the cell mask two planes, the grain and liquid masks two words, the crossing's tables 64
  entries. 62 materials fit; a test fails when the table outgrows them.
