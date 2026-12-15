# 0147 Water flow around wet chambers

15 December 2026, #450. Revises the quiet chamber guard in ADR 0141.

A 48 px chamber applied up to 12/s drag to the entire velocity of water a side
length away, fading to zero three sides away. In the shallow Lava cube layout
these regions overlap across the tank. The resulting terminal fall speed was
about 0.8 m/s. Pressure could not level the pool before the ordinary sleep
timer expired. The particles themselves stopped on a slope.

Keep the four-side cap on energy injected by a changing mask. For liquid
outside pores with no active inlet, make the loss depend on what the
pressure solve did during this substep.

* Use the distance from the centre as a contact approximation. Drag fades
  from half a side to three quarters of a side, just beyond the rest corners.
* Compare the gathered velocity with the incident velocity under gravity.
  Free fall differs by zero and hydrostatic support by one gravity step.
  Blend the mask guard back in over four to eight steps of excess velocity,
  using the squared ratio. Use the strongest response once at overlaps.
* Allow up to 0.6 gravity steps of additional speed in ordinary flow, down
  to the existing 0.2 at contact or under a shock. Keep the previous cap
  for active inlets, grains and liquid in pores.
* A changing chamber footprint can send a pressure pulse to the far wall.
  Track each slot whose snapped footprint changed during the existing
  150 ms pressure response. The slot bits fit in one reserved uniform word.
  This includes flex and rotation about a stationary centre. Bring back the
  guard in that region for the delayed loads, weighted by departure from
  free fall, from zero to half a gravity step.
* Brake upward motion as the squared rise speed approaches gravity times
  the cell width, the speed squared for half a cell of kinetic head. This
  catches a returning pulse without applying that loss to horizontal flow.
  Fade damping from one to three sides and retain the exemption for
  rapidly moving chambers.

These are numerical stabilisers. Removing the pressure guard away from
the membrane allowed the crest to jump above the release height. Applying
the full drag to the current held the original trough. There is no surface
reconstruction, redistribution of particles, change to sleep or extra pass.

Check both `tools/chamber-level-check.mjs` and the `flooded` case in
`tools/workshop-motion-check.mjs`. The former measures the actual particles
over a 480 px span. The latter puts the chamber between water and sand
and checks for renewed motion after the initial impact.
