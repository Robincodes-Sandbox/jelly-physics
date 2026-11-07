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

## Addendum: the even share-out (pixel-game-4#287, 7 Nov 2026, branch `wetstripes`)

The greedy walk was deterministic but uneven. In a cell given less than its grains want, the grains at the front of
the list filled and the rest stayed dry, so the soaked band drew as stripes: snowsoak (water) had 992 of 3900 grains
in the band dry, 216 cells holding a dry grain beside one at S 0.5 or more.

Each budget now goes out evenly. A grain's share of a budget B over its cell's caps c is `min(c, L)`, with L the
largest level for which the cell's grains take no more than B between them: `sum(min(c_j, L)) <= B`. That leaves
fewer than one unit per grain with room past L. Those units go one each to the first of those grains in `before`
order. What a full grain can't take goes to the others by the same rule. Every grain finds L on its own by halving
over `[0, max c]`, at most 32 walks of its list (`MAX_HALVE`), plus one walk for the totals and one for its rank.

- **Drain first, then gain.** A grain's gain cap is its room plus its drain, so the gain's level needs every grain's
  drain. A new kernel, `spread`, works out each grain's drain and writes it into a fifth word of the grain's list
  entry (`LINKW` 5). `apply`, one dispatch later, reads those drains and shares GAIN the same way. Liquid particles
  still leave as before: the first TICK in `before` order.
- **Exact, capped, deterministic.** The shares add up to `min(B, sum c)`, the same total as the greedy walk, so mass
  is exact to the unit. No grain goes past its cap. Everything is integers read from the list; no atomics claim
  anything.
- **The code.** `pore_share.wgsl` (the two kernels) is added onto the end of `pore.wgsl` as one module. `pore_arm`
  dispatches five kernels a slot (`KERNELS`). `pore_share.rs` is the CPU twin and its tests: exact, capped, within a
  unit of level, and independent of list order. It is also where the CPU backport would start.
- **Parity with 7d201c7 is retired.** The cells' words are unchanged, but the grains' words are not. Now that M2 has
  landed, `pore_7d201c7.wgsl` and `JP_PORE_PARITY` are gone. `tests/gpu_pore.rs` is the determinism test.
  `water_pairs_are_the_rows_bit_for_bit` still holds water's pair table to the old rows. That checks the table, not
  the shader.

Measured (snowsoak at 10 s on the soaked band, 3 px above the front; sandsink at 10 s):

| run | dry grains before | after | cells dry beside S >= 0.5 | mean S spread in a cell |
|---|---|---|---|---|
| snowsoak water | 992 / 3900 (25.4%) | 63 / 3701 (1.7%), 55 of them in the band's bottom 10 px | 216 / 0 | 0.438 / 0.050 |
| snowsoak juice | 1216 / 3701 (32.9%) | 154 / 3900 (3.9%) | 334 / 0 | 0.525 / 0.040 |
| sandsink | 0 / 1600 | 0 / 1600 | 0 / 0 | 0.052 / 0.051 |

Mass was exact every tick in all of them. The largest spread inside any one cell is still 0.48 to 0.89. That is a
grain that has just moved in from another cell: the shares are even, but what the grains already held is not
levelled. A fill to the lowest grain first would level it too. That is a different rule, worth trying only if Robin
still sees speckle.
