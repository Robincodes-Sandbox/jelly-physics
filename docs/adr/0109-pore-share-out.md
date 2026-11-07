# ADR 0109: the pore pass shares out in a fixed order

Status: accepted (pixel-game-4#216, #160), 7 Nov 2026. Branch `wetting`.

## Context

ADR 0011 makes the GPU path deterministic on a device: scatter goes through integer atomics because addition
commutes. The pore pass (`crates/gpu/src/shaders/pore.wgsl`) breaks that rule. `column` gives each cell three budgets
in units: TICK (how many liquid particles leave), DRAIN (what the grains give to the cell below) and GAIN (what they
take in). `apply` used to hand those out first come, first served: each particle ran `atomicSub` against the budget
and kept `clamp(old, 0, want)`. Every budget was spent exactly, so mass stayed exact. Which particle got the water,
though, depended on the order the threads landed in. With train merged (0d00e29c), gpu_sleep's
`an_edit_wakes_what_it_touches_and_no_more` saw 251 regions asleep in one run and 236 in the next, the same start
both times. With the `pore =` rows stripped from materials.toml it passed. Train's control run expects the same
start to give the same answer.

The particle index can't serve as the order. The leavers compact the buffer in thread order (pour.wgsl
`leave_pair`), so the index isn't the same from one run to the next. And nothing in the tick sorts particles by cell,
so there is no rank within a cell to borrow.

## Decision

`gather` links each cell into two lists, one for its grains and one for its pore liquid particles. Each particle
pushes itself onto the head with `atomicExchange`. That makes the list order thread order, but each list holds the
same set of particles every run. A particle's entry stores the next index, a key, and (for a grain) what it may
drain, `max(u - fc, 0)`, and its room, `max(cap - u, 0)`, all as they stood at gather time. The lists are one new
buffer, `pore lists`: two heads per cell, then four words per particle (`LINKW`). `clear` empties the heads. The
cells' own ten words don't change, so the JP_PORE_PARITY comparison against 7d201c7 still reads word for word.

The order is `before`. Particles are ranked by key, a hash of the particle's position bits. Equal keys fall back to
the x bits, then the index. `apply` never writes x, and the index only decides between two particles at one x with
one key in one cell. The hash means no corner of a cell always wets first.

In `apply`, each particle walks its cell's list and adds up what the particles before it want. The budget then goes
out greedily in that order:

- A liquid particle leaves if fewer than TICK liquid particles come before it.
- A grain drains `clamp(DRAIN - S, 0, s)`, where S is the drain the grains before it may give. Greedily, those grains
  drain `min(DRAIN, S)` between them.
- A grain gains `clamp(GAIN - (R + min(DRAIN, S)), 0, room + drain)`, where R is the room the grains before it have.
  A grain wants its room plus whatever it drained.

Every particle works out its share from the list alone and never reads another particle's state, which the same
kernel is writing. The results:

- Mass is exact in integer units. Each budget is spent up to `min(budget, total wanted)`, the same as before.
- No cell overdraws a budget, since the sums before each particle are exact.
- No cell stalls. A budget smaller than the demand still goes out in full, to the particles at the front of the
  list.
- The result is the same whatever order the threads run in.

`column` is unchanged. The one limit is the walk, capped at 4096 entries. A particle whose list runs past that takes
nothing, since it can't know what is left. A cell is 2 px square, and no cell comes near that many particles.

## Alternatives

- **Proportional shares**, floor(budget × want / demand), with the remainder handed out by a rule. The remainder is
  less than one unit per grain. Giving it all to one grain overdraws that grain when the budget is close to the
  demand. Giving one unit each to the first R grains in some order needs a rank anyway, and so does carrying it to
  the next tick, which also leaves water outside every grain and particle. Computing exactly also needs 64-bit
  products, which WGSL lacks. A rank gives exact greedy shares directly.
- **A bounded list per cell** of fixed size inside the cells buffer. Past its size, which particles made the list
  would be thread order again. The linked list has no size limit.
- **Rounds of atomicMin** to pick recipients one at a time. That's one dispatch per recipient.

## Consequences

- The pass costs one more buffer (16 bytes a particle) and a walk of a few entries per particle. `pore.wgsl` is 522
  lines.
- `crates/harness/tests/gpu_pore.rs` soaks a pond into a sand bed for 3 s twice from one start. It compares the
  units held per 2 px cell and every particle's position, velocity, material and pore word, as sorted lists. It
  also checks that the water placed equals the water at the end, to the unit. On the first-come `apply` it
  fails at the cells.
- Which grains wet first inside a cell is now a fixed hash order rather than scheduling noise. Over a cell of four
  pixels, the picture is the same kind of speckle.
