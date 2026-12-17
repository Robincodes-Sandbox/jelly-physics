# 0169 · Opt-in regional physics controls

17 December · #491, #490 · before implementation · extends 0168

The host knows what matters to the player. The engine knows which
particles share pressure, heat and support. Keep the former out of
the solver. Keep the public sandbox entry, settings, player and shipped
bindings unchanged. Build the extended WebGPU bindings separately for
High Meadow. Also run those bindings without controls against the
shipped sandbox as a parity test.

## Public contract

All rectangles use world pixels from bottom left, ends exclusive.
Counts are simulation particles. The caller supplies numeric material
IDs. No method is called by the sandbox.

- control_regions(width_px, height_px, limit) opts in on an existing
  sized world. Zero limit disables. Allocate a small fixed table, one
  entry per rectangle. No default quota beyond the existing engine
  allocation. Refuse invalid configurations. Clear at reset.
- control_activity(index, stride, limit) sets the region admission
  ceiling and the rate of discretionary work. Stride 1, 2 or 4 means
  every tick, every other tick or every fourth tick. Lower activity
  allows still matter to sleep sooner. Keep the same full integration
  rate for moving matter and all coupled pressure neighbours. Never
  integrate a four-tick step through a wall.
- control_emit(material, x, y, vx, vy) tries to place one moving
  particle at px and m/s. Check local and global room including offers
  since the last particle copy. Return acceptance. Rejected matter
  stays with its owner. Transfers by impact need reserved space.
- control_port(index, material, x, y, rate) sets a metered point source
  or drain. Signed rate in particle equivalents/s, zero off. A drain
  samples one pixel of its own material at a time. Report actual stock
  from the particle copy, since a pixel can be vacant or hold more than
  one particle. Bound work per tick, discard missed requests. Never
  erase a whole row, ground, a body or another material.
- control_motion(material, drag_per_s, full_s) sets material drag and
  the settle window. Zero drag and the shipped full window preserve
  the reference. Apply exponential velocity and affine decay. Do not
  change gravity, projectile time or the runner clock.
- control_read() returns a labelled asynchronous snapshot with region
  populations, awake occupied two-pixel cells, admitted and refused
  requests and metered port operations. Include the sample tick.
  Count occupied cells from particle positions and sleep flags, not
  the rectangular area or a claim about GPU dispatch size.

## Policy in the client

Use one 256 × 144 design screen per region. Intersect the camera
rectangle including zoom, then add a guard band. Visible regions get
the largest share, neighbours less, distant regions a trickle. Promote
ahead of motion, delay demotion, update only changed entries. Never
eject existing matter when its allowance shrinks. Keep the same resident
grid across nine rooms. A dry or sleeping region has no elapsed
physics debt. A waking arrival, support edit or moving body wakes the
existing neighbourhood. A region with flow, a burning body, a hot
source, a projectile or unsupported debris continues through every
tick, even behind the camera. Metered sources retain fractional credit
across updates. No replay burst when the camera returns.

Reserve capacity for destructive play. Throttle repeat streams first
and show backpressure. Preserve removal and movement at the cap.
Admit explosive or cutting events only with headroom for their debris,
including shots still in flight. Reserve an enemy's full breakable mass
at spawn. Each chip spends that reservation once. Transfer the remaining
mass on death and keep any unplaced fragments pending. Never count
the same piece as living material and loose debris. Exercise this
contract with a destructible test body before adding enemies.

A lava fall and a bottom drain exchange equal average flow. Correct
slow drift from the measured stock in the basin, with a bounded trim
and a dead band. The drain has no surface-height clamp. A dropped body
displaces the live liquid faster than the drain can respond. Keep the
overflow in the adjacent catchment. Test sustained undisturbed flow
for at least 120 simulation seconds within two pixels of the steady
median after warm-up. Then drop a solid and require measured spill
past a previously dry rim. Record first and last window p95 and counts.

## Evidence and limits

Compare recorded identical sandbox inputs, particle hashes, counts
and frame intervals with controls absent, on one device. Report timing
variance. Run workspace and viewer tests. Record normal travel and
sustained abuse, active cells and material totals by region, rejected
requests, p95 frame time and promotion frames. Recheck with all nine
rooms. Compare spawn/chip/burst mass to the received particles.

This bounds discretionary injection and settlement work. It cannot
guarantee arbitrary frame times for a fully moving world. A moving
pressure solve cannot safely be frozen at a camera edge. No disk
streaming, new enemies or sandbox UI changes here.

## Conserving a ground transfer · 17 December, before implementation

The first cutter run removed 16 cells with the rectangular eraser.
Only 699 of 700 water particles plus 16 chips survived. The eraser also
clears loose matter, including newly admitted fragments at that pixel.

Add control_release(x, y, expected, loose, vx, vy) for one fixed cell.
Coordinates are integer world pixels, velocities m/s and both material
IDs come from the host. With controls disabled return false. Refuse stale
contacts, protected or absent ground, invalid fragments and over-budget
offers without touching the cell. Queue one fragment at the cell centre
through control_emit first. Only then vacate that single ground cell via
the existing ground fracture path. Never erase other particles. The host
chooses impact conditions and mapping, including any density conversion.
The sandbox never calls it. Check exact counts, refusal and unchanged
sandbox hashes before publishing the new binding.

## Transfer under moving masks · #497

A vertical cut under a standing runner exposed a second loss. Two separate
cuts of 217 and 1,626 cells each lose ten on the first full-width row.
The host accepts a replacement against the old ground. Before the GPU
admits it, a moving mask can already cover the newly vacated pixels.
The ordinary inlet rejects every such candidate.

Tag only the reserved transfer in queue_fragment. Still reject fixed ground.
When a moving body covers the fragment, give it the same collision response
as loose matter the mask overtakes mid-step. Clear the tag before storing
the particle. Keep ordinary pour rejection in place. Check counts at rest
after the readback delay, including a split deck and both underfoot cuts.
No new solver setting or behaviour on the unconfigured path.
