# 0062 2D for now: the hinterland parked behind ?flats

Status: accepted, 2026-10-25. Robin: "I want to make this purely 2D, but keep the hooks for moving back into 3D at a
later date."

## Context

The hinterland (ADR 0050) took the branch from 8 to 10 October: flats stacked in one grid, the 3D look, crossing in
depth, and sleep on the GPU to make resting scenery free. Every 2D change of those days landed on the same branch
(ice and phase change, the hose, session recordings, the pressure anchor, the pour as a volume source, the frame
stepper), and master stayed at 7 October.

The flats were built with K = 1 as the plain sandbox, a tested identity (ADR 0050, Verification), so the 3D work is
already behind a switch:

- the viewer takes `GpuView::create`, not `create_flats`, and builds none of the flats UI;
- the 3D look's kernels and buffers are not built (`live/look.rs`, `ctl.nflat > 1`), word-sized stand-ins bind in
  their place;
- the crossing is off (`live/cross.rs`), the back flats' gravity row is MAX (`flats::gravity`);
- `view.wgsl` returns early from its flats tests on `nflat <= 1`.

What K = 1 keeps from the 3D work is the part that was always general: sleep on the GPU (ADR 0050 stage B, a world
at rest drops off the active tile list), the pressure anchor it needed (ADR 0060), the per-flat CG scalars (one
flat, one set), and the inspection tooling, which runs at k = 1 to 5.

## Decision

- **Master is the 2D engine.** Fast-forwarded to hinterland at dbe11e1, so it has every 2D feature and fix of 8 to 10
  October, and the viewer starts with one flat. `?flats=3` (up to 5) still opens the hinterland.
- **Hinterland stays the 3D branch**, three flats by default, resumable from its STATE section and ADR 0050.
- **No 3D code is removed.** The flats cases (`data/cases/19` to `21`, `flats/`), `flatscross`, `flatsdrop`,
  `flatsprobe`, `inspect` and the look measures stay and keep running, so the hooks do not rot.
- **New work is 2D.** Bugs from the inspection rounds are fixed where they live in the front flat's physics (soil
  carrying load, gravel sinking through soil, the shore churn that keeps water awake); the 3D-look bugs and the two
  paused agent branches (`paused-crossing-16`, `paused-look-33-18`) wait for the hinterland's return.

## Consequences

- A 2D change that touches a kernel the flats share (P2G, classify, sleep, the pour) still has to keep K > 1
  building and `jp cases flats/ --gpu` where it was; that is the price of the hooks, and it is small.
- Owed: a quiet-machine reading of K = 1 on master against the reactions tip (9191ceb, the 2D engine before any
  flats code), `jp budget` and `viewbench`, to show the flats cost nothing at one flat. The 2026-10-25 machine was
  at load 20 with the GPU 31 % busy.

## CPU backport

None: this changes a default. ADR 0050's backport notes stand.
