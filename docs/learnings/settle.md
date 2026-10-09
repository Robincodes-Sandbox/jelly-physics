# Settle and wake

- Still is not at rest. A flat oil-under-water interface is still for about 4 s before the Rayleigh-Taylor wave grows
  from noise; a speed test settles it and the oil never rises. Unstable equilibria need their own test (ADR 0019,
  stable rest only). The test is per column run, not per adjacent pair: the bottom oil rows sit on oil.
- A woken elastoplastic grain starts with no stress and sags about 3.5 px/s while it rebuilds; with wake at 4 px/s
  that sag wakes the next grains and a sleeping heap wakes itself in a cascade. Wake sits at 8.
- A resting sand heap's jitter peaks at 1.3 px/s, so still at 1 px/s never settles the heap; still is 2.
- Settled heaps are rigid under load: gravel ends 9 deg steeper asleep. Fixing it needs wake on load, which needs no
  sag on waking.
- The t = 0 sample of a case comes before its fill commands: conservation bands start at 0.1 s.
- `jp cases --set settle.enabled=x` overrides a sweep on the same key, so both variants run the same.

## On the GPU (ADR 0050 stage B)

- Per-particle stillness never passes on the GPU's liquid: the solver leaves a few px/s of residual on every particle
  at rest. Judge a region's mean velocity instead.
- A sleeping region is a solid wall to the grid. Whatever moves toward it must wake it before it arrives: a fast
  particle wakes a reach scaled by its speed, and an awake moving neighbour wakes a sleeping one. Without these, a surge
  breaks off sleeping water (mass leaves the box) and a wave reflects off a sleeping sea.
- A flats box is open above its 224 px walls. A dam break's spray clears them now and then, hits the next flat's floor
  from below and leaves the world: one run in eight under 0.2 % nudges of a setting, sleep on or off. That is chaos,
  not a mechanism; conservation cases about something else carry `lid = true`. Nudge a setting and run eight before
  blaming a change for a mass loss.
- Soil and water churn into each other along a submerged slope at about 1 px/s, which keeps the sea's edge awake and,
  by the support rule, the water over it: an island's water sleeps 15 to 22 %.
