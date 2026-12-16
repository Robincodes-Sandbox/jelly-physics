# 0164 · Running through a pool

16 December 2026 · #479, #464

## Evidence

Group the 2b754dd1 markers by material and scenario, exactly as in
0162. Water in motion leads with 9,194 pixels. The largest individual
contribution to that group is the HIGH running player. At tick 8 the
inspector marks horizontal ribbons over an otherwise smooth trough.
The same-tick JPS1 centres follow the dip below the projected lines.
Keep the four-connected drop exclusion and both density settings.

By contrast the space below the baked bean pulse is a genuine hollow.
Compare the two archived viewers and keep the real particle silhouette
rather than extending the splash. The separate lake scenario is led
by layered jelly, honey and lava. Leave those materials for Robin.

## Approach

Isolate the contributions of bridge, immerse and the local boot pass.
Avoid projecting individual scanlines above an unfilled wake. Retain
the pool at body contact and between continuously supported banks.
Compare all 26 motion cases, count water separately and rerun W3.
Do not change the inspector, opacity cutoffs or dynamics.

## Decision

At HIGH sample 8 the first run had 59 seams and 26 strands. Disabling
the boot pass changed that to 62 and 26 and raised the missing count
over 60 samples from 26 to 606. Limiting only the later bridge pass
left 59 and 26. The immersion pass allowed 32 play pixels of clear air
behind a passing character. Apply the same two-pixel contact reach we
use at a moving platform. Include a supported slit next to the sprite
in that classification. Otherwise the neighbouring row still projects
across the wake.

Applying the restriction to the separate volume bridge as well broke
the held waterline test. It exposed 259 LOW and 1,047 HIGH samples.
Leave the bank-to-bank depth bridge intact. With only the immersion
change those counts are zero. Neither the inspector nor the solver
changes. Samples run on the GPU vary across resets, so verify the
same scene in isolation as well as in the original matrix order.

## Short replay

With the same stride build on both sides, the 24 water motion cases
had 5,459 seams and 3,479 strands before, 4,518 and 1,926 after.
At HIGH sample 8 the running player moved less than 0.002 play pixels
between captures. The counts fell from 59 seams and 26 strands to
zero and one. The exit still exposes a real trough beside the step.
Over 60 samples the HIGH exit flank count fell from 960 to 853.
Keep the result flagged.

## CPU backport

The CPU renderer has no equivalent foreground pass.
