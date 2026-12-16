# 0159 · Measure foot motion in play pixels

16 December 2026 · #478

Use the shipped Workshop scale of 37.5 mm per play pixel. At both
densities walk continuously for 600 ticks, reversing at the same two
landmarks so each walk revisits the same surface. Test a rigid floor,
a level loose bed and freshly poured sand. Log the start and every
position, velocity, direction, grounded state and tick. The short
15 mm Workshop tests remain unchanged.

The requested bound is one play pixel per frame. Test vertical changes
directly and report horizontal displacement separately. A normal stride
at 114 px/s is 1.9 px per tick. Test excess motion against integrated
horizontal velocity, and measure second differences including turns.
Check travel and climb to catch a stationary or buried actor. Treat real
unsupported falls, jump arcs and rigid step-ups separately. Keep their
existing controls. Never smooth the rendered player away from its body.

## CPU backport

The runner is shared. Use the same terrain-contact limits at every scale.

The 10 s runs found 1.8 px rises at the old boot lift limit on both
sands. On descent the top patch can linger under the trailing toe,
then the lead boot loses the downslope. The character falls for a few
ticks despite having a reachable tread. Limit the loose-ground stride
to 57 vertical play pixels per second (0.95 px per tick, leaving
room for sweep rounding). Carry this limit through the last bank-to-rock
contact. A boot can see hard ground two pixels below its sole even on a
flat. Take the full downhill snap only when the old footprint blocks
the new resting pose. A real ledge still gets its four-pixel snap. Only support a descending step
within leg reach, moving off a bank at walking speed. Never arrest a
jump, a fast fall or a drop over empty space. Keep collision sweeps
against solid terrain and do not change the player's drawing position.

## Replay

Run `node tools/controls/stride.mjs "$URL" target/stride` on each
build. Each file has 601 poses and 600 differences. Open the walking
receipt in W3 to compare them. Across the six walks 168 steps exceeded
one pixel before and none after. The largest horizontal integration
error was 0.00003 px. Two extra fresh pours per density also stayed at
or below 0.95 px. The existing downhill fixture kept all 20 contacts.
