# 0141 Workshop motion and water

14 December 2026, #396–402. Follow-up to 0138–0140. Keep one playable plane and one
source of material. All distances below are play pixels unless stated otherwise.

## Surface and bed

A deep vertical streak came from giving a single water texel the entire run of grains
below it. Each grain now looks up through at most twelve pixels of uninterrupted bed.
A real pool must continue three pixels above the contact and extend to both sides.
The tint fades into the bed. Two liquid banks can still tint a sinking clump from
either side, fading from ten to eighteen pixels. Keep the particle seed for the
occasional grain visible in opaque liquid. The cover bit prevents a second tint.

The second streak followed the worker even over a bare floor. Counting each column's
own optical path projects a change at the waterline onto every pixel below it. Keep
that path in the eleven high bits of the existing flag word. Interpolate light between
two shared, weighted depth samples eight pixels apart. Only the same liquid contributes.
Leave the first two pixels sharp and widen the effect over the next fourteen. Under the worker,
use the flanking depth even at the first exposed row. The
colour pass reads immutable path bits, including for filled pores. Reject detached
spray as a trough rim. This reuses existing dispatches and storage.

At a chamber, match all rim depths of the same slot. Accept a slit up to six pixels
only between matching banks with liquid above both. Composite sediment over the
existing foreground so a nearly transparent grain does not remove a whole band.

## Wet sand underfoot

The first served replay exposed seven transparent pixels between the boots.
The surface liquid was too broken up to qualify as a pool and the saturated
grains too sparse to count as burial. In the sprite row pass, keep looking
past a loose grain for a supported bank. For an incomplete row require six
occupied samples on each flank, with sediment fourteen pixels above at least
three samples. Only fill empty background between those banks. Stop at other
bodies and terrain. Read final colour within this row and immutable grain flags
above. No new dispatch or particle is needed.

The fixed soles case had 100 transparent pixels before the change and zero after.
A dry slot nearby and a walled cavity stay clear. Pass repeated names to
`tools/depth-visual-check.mjs` to retain numbered captures of the moving bank.
Fourteen consecutive wet replays passed all three frames each.

One served repeat later showed a water line through the waist. In the fixed
case a three-pixel channel runs under the bed and crosses the sprite. Sample
the central row. Twenty exposed pixels before, zero after. A contact on each
side needs at least six columns of grain four pixels above and below the
channel. Use a clean grain on the current row as the light source. A lift of
the soles can leave a gap up to four pixels below a boot, so include that row
in the empty-background check. A single clear pore surrounded by matter on
all four sides can carry a drop flag without a visible pixel. Check the drawn
background there before excluding spray.

## Motion and feedback

The ring-spreading term already handles impacts. Add loss to the slow tail of
reflected waves in pressed, unfrozen liquid, excluding driven blocks, moving bodies,
the source's first 0.2 s and free drops. Apply the same exponential decay to velocity
and both affine rows, at 0.056 times the inverse cell gravity time, capped at 1 per second.
Its weight fades between 0.6 and 2.7 times
the gravity speed at grid scale. This is a game approximation for out-of-plane
dissipation. No liquid is removed by damping.

Readbacks can arrive a tick late or in batches. A single narrow jet still needs to
move the chamber, while sustained opposing or broad face contact entrains part of
the surrounding medium. Build a contact fraction at 0.65 per second and release it
at 2 per second. Partial loading targets half. Full loading requires contacts
on all four sides or more than 2.5 side lengths of wet pressure faces. The
shallow crossing measured about 1.6 and the flooded fixture about 5.5, including
the edges of the pressure passages. A pressure readback can lose contacts before the
water leaves. Once the accumulator is above 60%, keep the load while 12 of 81
interior probes still find loose matter in the projected passages. This uses the
player's particle snapshot and requires no additional GPU readback.

Cube that fraction for the response so an initial hit can flex the
membrane. Use the displaced mass of water as the reference added inertia. Weight and
pressure get the same translation factor to keep the static balance. Apply implicit
drag to translation and relative motion separately. In the pressure
projection each of the four side stamps responds with
the shared chamber inertia. Using its quarter load there let one side accelerate
the water as if it had broken free, causing repeated surges after the centre had
settled. The bed still sees one quarter of the weight per side. Keep unapplied
pressure increments
per node over a response time up to 150 ms. Direct collisions and the pointer stay
immediate. A quarter of a simulation pixel of hysteresis keeps nearly stationary wet
nodes from toggling the grid mask. A fully fixed burial clears the stored load.

Pressure connects distant cells in one solve. After sustained contact (over 60%
on the contact accumulator, about 0.92 s at full rate), limit the speed a changed
mask can impart within four side lengths of an intact chamber. Retain the incoming
speed, gravity step, active inlet and local centre speed, with an extra fifth of a
gravity step for pressure. Use the fastest local drift where two regions overlap.
A spinning corner elsewhere used to raise the allowance across the entire pool.
In the same region a quiet, immersed chamber dissipates eddies. Velocity decays
at up to 12 per second and the affine terms at twice that rate. Fade the loss
between one and three side lengths, and between 0.25 and 0.75 m/s chamber drift.
Exclude active jets, grains and liquid in pores. Count overlapping regions once.
This is a game approximation. It can soften pressure exchange nearby, so test the
shallow bank crossing, hose deflection and slosh along with the flooded case.

Centre the two open rows of a chamber's eight-row pressure tile on its seam.
The grid stays fixed as the chamber moves, with one open row on either side
of a tile boundary. This keeps a shallow crossing lower at a floor near the seam.
The open area stays at half and the full-height solid cores still receive jet
loads. A shallow film can still stop at a core, as in ADR 0139.

## Player

The alpha mask still decides contacts. Static support must extend along a straight
or diagonal run spanning two play pixels, including across the sample. Ignore detached
body masks up to two pixels wide and tall. A supporting grain needs a continuous
backing layer. These rules only affect the player's movement.

Separate held swim from the jump edge. Test water on both flanks at five heights,
plus the head, with real wet edge contact. Holding up drives a stroke. The last
kick near the surface uses the regular swept movement and can only fire once per
press. Dive takes priority. Burial, low ceilings, air and heat still apply.

The Workshop keeps its existing slot byte. Slot four repeats an arcade action and
slot five emits the selected solver material through the ordinary pour input.
The shoulder sweep, trap state and health gate the outlet. The hose follows the
same pressure, depth and accounting path as pointer pours. Saves retain the slot.
A new viewer defaults the picker to water. Held inputs and transient fluid loads
are local to play.

## Checks

Run `node tools/workshop-motion-check.mjs URL target/workshop-motion` serially on
Metal. Inspect the PNGs and motion.json. Repeat the flooded case to exercise
readback timing. The fixtures check deep tint and retained rim, a slit beside a
chamber, stepped water decay and count, chamber area and motion, unsupported chips,
swim exit and shade continuity at two densities, and both tools. Also run
`tools/check-depth.sh`, gelatin-check, workshop-check and workshop-entry-check.
The native runner tests cover a thin row of grains and diving under a roof.

## CPU backport

The shared runner and carried modules contain the control rules. The CPU showcase
would need the same neighbourhood queries, tick input, summed face loads and pose
publication. Accumulate per-pixel optical paths before final colour and sample them
over the same play-scale footprint. Apply the slow-wave loss only in a sandbox
with depth enabled. Leave reference scenes and the parked stacked flats unchanged.
