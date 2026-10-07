# 0040 A frame budget, allocated by phase

Status: accepted, 2026-10-07. Robin: "figure out using maybe this machine as a kind of a mid level GPU that we're
aiming at. Figure out the overall budget and figure out what you're allocating within that budget ... if you need
to add a new feature, then you're running at a budget, then you have to optimize something else."

## Context

Features land on the GPU path (ADR 0035) one after another: several densities, grains with friction, viscosity.
Each costs something every substep, and nothing so far said how much was allowed or what was left. `jp bench --gpu`
timed the dam break, not the sandbox Robin plays in, and no check failed when a feature got expensive.

## Decision

- **The target is this machine**, an Apple M5 with a 10-core GPU, taken as the mid-range device. 60 frames a second:
  16.7 ms. The GPU lane gets 10 ms, the solver and the picture; the rest is the browser's.
- **Allocations by phase** in `data/budget.toml`: scatter, grid, pressure solve, overfill solve, extrapolate, gather,
  friction, viscosity, view, and a reserve. They sum to the lane. Dispatches a frame are budgeted too (2200), since
  each costs the browser CPU time to record.
- **`jp budget` is the check.** Four reference pours at the viewer's canvas on the live GPU path, timed by phase with
  GPU timestamps each second; the worst second of each against the allocations. Non-zero over budget on a quiet
  machine. A phase with no allocation is over.
- **The rule.** A feature that adds a phase or grows one takes its time from the reserve, or from another line by
  making that line cheaper first, and changes `data/budget.toml` and `docs/BUDGET.md`'s changes table in the same
  commit. `docs/BUDGET.md` is the running answer to "what's the budget looking like".

## Timing on Metal

Timestamps resolved in the same submission as the passes come back unwritten for the last few passes on Metal; they
are resolved in a second submission once the first is done. A pass of one dispatch pays a barrier that a phase pass
shares, so phases are timed as one pass each and the per-kernel split is a guide. Each second takes the least of
five readings.

## Consequences

The first reading leaves 3.3 ms of the lane unused at the worst pour and 1.2 ms unallocated. Friction (2.4 ms and
220 dispatches a substep) and the two solves (4.2 ms together) are where savings come from. Bodies (ADR 0036) need
an allocation before they land.

## CPU backport

None: the budget is the GPU path's. The CPU path is frozen (ADR 0035).
