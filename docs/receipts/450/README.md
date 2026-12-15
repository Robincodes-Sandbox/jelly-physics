# Water around the Lava cube · #450

15 December 2026 · `controls` · base `43976bd3` · fix [df74b66f](https://github.com/Robincodes-Sandbox/jelly-physics/commit/df74b66f1bc3dc74ecd995a2f9e051aae54e5d9f) · no deployment

After 18 s the tank with cubes had **4 px** of surface variation across
480 px, down from **42 px**. The mean height difference between the left
and right quarters fell from **32.9 to 0.8 px**. The no-cube control stayed
at 7 px of variation. All four runs retained 38,400 water particles.

### Before · 64–106 px

![Water slopes down to the right of the lava cube](before.png)

### After · 88–92 px

![The surface settles across all three cubes](after.png)

## Reproduction

Run `node tools/chamber-level-check.mjs http://127.0.0.1:8796/ target/chamber-level`
against a local static viewer with WebGPU on Metal. The baseline and fixed
runs used the same test. The former failed the blocked surface assertion at
readback tick 1078. The screenshots show frame 1200. Particle readbacks lag
the displayed frame by two ticks in both runs.

The Lava cube preset in `public/viewer/workshop-scenes.js:51` uses honey,
lava and water chambers for the three objects visible against Twilight City.
Let them drop for 120 ticks into the preset's shallow pool. Release 23,520
water particles in a taller sheet on the left and a shorter one on the right.
Repeat with the same pool and release but no chambers.

Measure the highest two consecutive half-filled rows in each of forty
12 px strips, including both walls. The table gives the highest minus
lowest waterline in play pixels. Time is measured from release at 60 Hz.

| Seconds | Before, cubes | After, cubes | Clear, both |
| ---: | ---: | ---: | ---: |
| 0.5 | 42 | 43 | 40 |
| 1 | 45 | 42 | 39 |
| 2 | 42 | 36 | 46 |
| 3 | 42 | 22 | 21 |
| 4 | 41 | 12 | 22 |
| 5 | 41 | 9 | 17 |
| 6 | 40 | 4 | 13 |
| 8 | 42 | 4 | 10 |
| 12 | 42 | 5 | 7 |
| 16 | 42 | 4 | 7 |
| 18 | 42 | 4 | 7 |

[Before samples](before.json) · [After samples](after.json)

The last five samples must stay within one 8 px sleep region overall
and two 2 px pressure cells between the end quarters. The check also
bounds residual speed and detached spray, requires the chambers to survive
and compares free fall over the middle cube with gravity. At tick 134 the
control fell at 2.289 m/s. With chambers it went from 0.758 to 2.207 m/s.
Two additional fixed runs ended at 5 and 4 px of variation.

## Cause and checks

[ADR 0147](../../adr/0147-chamber-waterline.md) describes the fix.
Overlapping regions of drag slowed both the incoming sheet and the
levelling current until the sleep timer froze the slope. The guard now
tracks changes in the occupied cells and retains the stronger response
during delayed pressure loads. Positions, mass and rendering are unchanged
by the guard itself.

The matched test reproduced the
slope and slow fall, but did not reproduce a detached plume above the
release height on the old build. The highest water row over the lava cube
after the initial impact fell from 114 to 104. In a [second pour](second-pour.json)
at canvas (64, 20), 12 px wide and 10 kPa straight down for 60 ticks after
frame 1200, the surface spread three seconds after shutoff was 44 px before
and 7 px after. Both runs ended with 39,114 water particles.

* Native gate passed 490 tests with 7 ignored. Formatting and Clippy passed.
* All 51 upload checks and `tools/viewer-check.mjs` passed.
* All 28 Workshop motion cases passed. [Ten more flooded sand runs](flooded.json)
  stayed below the 0.2 m/s late water RMS limit. Worst reading was 0.1871 m/s.
* One cold run hit the 1.5 s first-tick guard during concurrent checks.
  The ten reruns and full suite passed with the same limit. Earlier runs
  also exposed intermittent movement checks tracked separately in #451,
  #452 and #453.
