# High Meadow gameplay review 1

17 December · #489 and #488 · baseline 5a12f575 · seed 487

Keep ADR 0168. All changes belong to the game client. Reuse the public
solver, renderer and unchanged Workshop player. Replay fixed-tick inputs
on the reference and candidate. Save the seed, settings, input edges and
per-tick outputs. Only the corner snag is in this pass.

1. **Organic routes.** Generate connected chambers, pits and alternate
   exits. Record clearance, reachable ground and actual runner traversals
   for each seed. Flag pits with no playable exit.
2. **Movement.** Reproduce the shelf snag first. Trace feet, velocity,
   input, grounded and trapped flags from both directions. Require a clean
   landing or fall and continued progress without teleporting. Later sweep
   tap and hold durations for height, airtime, landing and missed jumps.
3. **Firing.** Replay taps, holds, releases and weapon changes. Compare
   trigger ticks with muzzle events, cooldown, projectile count, recoil and
   impacts. Flag extra shots after release or a doubled tap.
4. **Camera and 3 × 3 exploration.** Follow climbs, drops, reversals and
   stops across all nine rooms and back. Plot zoom, view centre, player
   margins and aim round-trip error on desktop and phone. Check for clipping,
   oscillation, missed seams and failure to return to resting zoom.
5. **Calmer material.** Replay identical wall jets and pool drops. Target
   roughly half the initial rebound speed. Measure crest height, velocity,
   mass and time to stay within two pixels of level for a second. Preserve
   player timing and reject apparent calm from lost material.
6. **Scale.** Sweep game settings at 1, 1/2 and 1/3 water scale. Compare
   jet width, splash height and travel in player heights, displaced volume,
   particle cost and frame intervals. Keep the runner scale fixed.
7. **Three weapons.** Prototype a lava thrower, gravel scattergun and
   water cutter. Log shots, range, deposited mass, terrain removed and
   damage against identical targets. Verify distinct effects and budgets.
8. **Ground detail.** Build rock outcrops, pebbles and grass tufts from
   existing material cells. Compare contact masks, initial emissions and
   anchored counts over 600 ticks. Reconcile each blast with loose debris
   and check unchanged terrain outside the impact region.

After the reset on 21 December, resume movement and camera before the
remaining systems. Keep the sandbox checks as a separate regression gate.
