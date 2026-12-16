# 0163 · Separate slope travel from one-frame bob

16 December 2026 · #478

Count adjacent positive then negative changes in the 600-tick foot trace.
Report the inverse and the longest alternating run too. Count every pair
without thresholding and repeat on round(y * density), the vertical
sprite origin in Runner::origin. Assign each pair to its middle pose.
Keep the fractional body positions. At HIGH a screen-grid step is half
a play pixel. The final display scales this grid with the camera.

A 95th percentile of 0.95 px alone says nothing about direction. The
original fresh walks show 47 and 38 up-down pairs but only 1 and 4 at
the rounded origin. Two repeats show short visible oscillations too.
Separate sustained grades by measuring how many capped steps continue
in the same direction. Repeat fresh LOW and HIGH three times, retain
the level controls and rerun the old terrain checks. Preserve the
one-pixel bound, travel, crest height and gravity in free fall.

The seat and height probes disagree on a rough crest. Test keeping the
same tolerance for a planted sole on uneven and level treads. Do not
drift down through a supported stride on the following tick. Keep the
vertical speed budget, camera and rendering unchanged.

A single-sample tolerance still launched one-frame rises followed by
settling. Use two consecutive supported measurements in world coordinates.
Clamp the current foot to the interval between them. When they disagree on
which way to step, the boot can stay planted. When both see a rise or
a drop, take the nearer height. Never carry a sample across loss of
support, a jump, water or a stationary pose.

On a cohesive ridge the same delay could let the leading toe run
into the bank before it rose. Two trials failed the 150 px crossing
(137.6 and 139.3 px). Use the existing immediate step wherever the
contact probes find cohesive grains. No change to their cohesion or
to the material simulation.

On the gravel hill the previous build crossed six times out of six.
The delayed step missed the ridge in two of three isolated repeats.
Waiting until the toe was buried by more than three rows still missed
two of four. The two uphill probes already require backed rows, so
take an uphill step on that ramp immediately. Also step onto a bank
from a firm floor immediately. Keep the paired samples for loose
crests and for settling down onto a lower tread.

Checking the ramp alone still left eight LOW sprite reversals over
30 seconds. The series showed grounded steps such as 15.60, 16.55,
16.35 px as the last grains moved off the floor. If the last bed height
supported this pose and only the firm sole contact remains, use that
contact for the missing sample. The old height is consumed. The next
tick can settle normally and an unsupported step gets no delay.

## CPU backport

The runner and its shape are shared.

## Replay

Run `node tools/controls/stride.mjs URL target/old` on the baseline,
then repeat with `target/oldrep1 fresh` and `target/oldrep2 fresh`.
Use the same commands with new in place of old on the revised build.
Run `node tools/controls/bob.mjs target/old target/new docs/receipts/TEST-W3/bob`.
The receipt uses the original 0159 traces, including both fresh repeats.
The script checks that both physical and visible reversals go down at
each density, as well as the existing stride bounds.

## Result

The maximum p95 stayed at 0.95 px. Mean travel over 10 seconds changed
from 1085 to 1086 px. Physical up-down pairs fell from 154 to 13 on LOW
and 117 to 5 on HIGH over 30 seconds each. At the sprite origin the
totals fell from 8 to 1 and 21 to 4. All 25 continuous-contact sprite
pairs disappeared. Each remaining pair included a tick without support.
The second HIGH run still has a double reversal at ticks 547 and 549.
The loop checks continuous support separately while retaining all
airborne ticks in the original count.

The 11 Workshop walks passed, as did three additional gravel crossings
and three soil crossings. All 32 volume and 17 depth probes passed.
