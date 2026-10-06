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
