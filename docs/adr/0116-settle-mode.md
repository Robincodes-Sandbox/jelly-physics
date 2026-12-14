# ADR 0116: settle mode, steady water and the world's settled signal

Status: accepted on branch `settle` (pixel-game-4#269, #270), 7 Nov 2026. A game choice, not a measurement.

## Context

Robin, 7 Nov: "simulated material that's also designed to settle more quickly ... 3s of high simulation then switch
to a mode where it settles more rapidly, also "steady state" sims like water will lap gently, and if e.g. interacted
with it does "simple sim" e.g. if we flood a tank ... water to act realistically but for general gameplay state should
have the simple sim state".

ADR 0050's sleep puts an 8 px region to sleep once its particles' mean velocity has stayed under `[settle] still_px_s`
(2 px/s) for `settle_s`, with its neighbours and the region under it at rest. Water at rest never gets there: the
solver's own residual keeps a few px/s in it every substep, so a pool, the sea round an island or a beach's water stays
awake indefinitely, and nothing tells a turn-based loop (#273, #274) that the world has stopped.

## Decision

**Each region carries an age**, the ticks since it was last disturbed, in the sleep's region words (sleep.wgsl `AGE`,
with `REQAGE` and `NAGE` for the tick's working). A region is disturbed afresh (age 0) by a wake rectangle (an edit, a
body that moved, a blast) or matter spawned in it (`Live::wake_spawns`, called from `offer`, so a pour or a burst's
debris wakes the regions it lands in, a rectangle per run along a row), or by a particle within reach faster than
`disturb_px_s`. A slower particle that asks a wake hands on its own region's age, and an awake region that is not
still hands its age plus one to its neighbours. Everything else ages by one a tick. All by `atomicMin` on integers,
so the order particles come in never matters (ADR 0011), and no age is ever undercut by one older.

**Settle mode** (`[settle_mode]` in data/settings.toml, units in the comments):

- `full_s` (3 s): a region younger than this runs the full sim untouched.
- Past it, its awake particles' velocity and affine parts (`v`, `cu`, `cv`) are multiplied each tick by a factor
  ramping over `ramp_s` (1 s) to `exp(-damping_per_s / tick_hz)` (10 /s). Positions and mass are untouched; nothing
  teleports. Damped free fall tops out near g/10, about 65 px/s, under `disturb_px_s` (100), so settling matter never
  disturbs itself. The particle's material word carries bit 30 (SETTLING) while it is damped, for the map.
- Past the ramp and `quiet_s` (0.5 s) a region is **quiet**: its residual mean no longer stops it being still, and a
  wake asked of it counts only when a particle in reach was faster than `quiet_px_s` (30 px/s) or came from a region
  not yet quiet (`req_blocks`, `REQ` bit 2). So water's jitter falls asleep through ADR 0050's sleep, unchanged: the
  same neighbour, support and arrival rules, the same exact sleep and wake, no parallel machinery.
- A region that is quiet but held awake by an arrival (water seeping into sand reaches regions asleep, and an arrival
  wakes its region; sleep must not cut it off) keeps the damped sim and is counted quiet.

With `enabled = false`, or the run-time switch off (`Live::set_settle_mode`, the viewer's `?settlemode=0`), the full
window is NONE and nothing is ever quiet: the reference, ADR 0050 as it was. Settle mode acts only inside the sleep's
kernels, so with `[settle]` off it is off too: non-flats GPU cases run with sleep off already, and flats cases switch
it off unless the case sets `settle_mode.enabled`, so every case band measures what it measured before.

**Steady water** (#270): a non-grain particle asleep is drawn lapping, its splat raised by a travelling wave
(settle.wgsl `lap`, two sines, `lap_px` 0.9 px high, `lap_wavelength_px` 48, `lap_period_s` 3.2). The particles stay
asleep and cost nothing; only the draw moves. Touched, a region wakes through the sleep as before, runs the full sim
for `full_s`, and comes back to steady through the above.

**The settled signal.** The sleep's commit sums, per tick, the regions holding matter on the full sim, settling,
asleep and quiet, and the youngest awake region's age and the youngest at all (mode words 8..13, integer adds and
mins). The live readback copies these 32 bytes with the speed, so they cost no extra map. `Live::settled()` is true
when a summary has been read and every region with matter is asleep or quiet; `Live::settle_since_s()` is the youngest
age in seconds. The webgpu view exposes `settled()`, `settle_since_s()` and `settle_counts()`; the turn loop reads
those and nothing else. Settled therefore means: nothing disturbed for `full_s + ramp_s + quiet_s` (4.5 s) and nothing
near faster than `quiet_px_s`; most of it asleep.

**The viewer**: the status line ends "full sim 1.2 s", "settling 3.4 s" or "settled (n quiet)"; L or `?settle` shows
the settle map (overlay 3): full sim red, settling amber, asleep grains grey, asleep water blue.

## Numbers

`crates/harness/tests/gpu_settle.rs`, the island start (every region disturbed at t = 0), then a splash in the sea's
left basin at 6 s (2 m/s up):

- on and off identical to 3 s; the first settling tick is 179 (`full_s` 180 ticks);
- on train 497acbae the start settled at 4.5 s with settle mode (263 regions asleep, 95 quiet) and never without it
  (about 155 regions awake at 16 s). Train's pore pass (ADR 0109) soaks the contact water into the sand, and since
  the merge (train 52b8f801) the start settles both ways: 3.2 s on, 3.7 s off;
- after the splash: settled 4.9 s after it and all asleep at 7.9 s with settle mode; without it 80 to 86 regions
  of sloshing sea stay awake through 16 s;
- a kick at the summit restarts its own regions only (13 of 361), and the world is settled again 0.55 s after it;
- mass exact throughout: particles by material, water counted as particles x U plus the units the grains hold.

`crates/harness/tests/gpu_sleep.rs` (an edit wakes what it touches and no more), `gpu_overlay`, `gpu_picture` and the
granular repose cases read the same as on their train base (sand-repose 29.98, gravel-repose 35.19, both runs).

## Timing fixture, 14 December 2026

In #383 the still island fell asleep at tick 175 with either setting. Ordinary sleep is allowed during the undamped interval. A measurement of the first damping tick requires some water still moving when that interval expires. The timing case now starts both runs with a small upward ripple in the left basin at 0.75 m/s, below the disturbance threshold. Damping first registered at tick 180. The later 2 m/s splash, 6 s and 14 s limits, comparison against disabled damping and exact mass census are unchanged.

## Consequences

- Matter disturbed and left alone stops in a known time, and the turn loop can wait for it.
- A slow flow under `quiet_px_s` that has gone on for longer than 4.5 s freezes where it is when its region sleeps:
  a very slow seep or creep stops early. A lower `quiet_px_s` or a longer `quiet_s` lets it run; 15 px/s was
  tried and left the island's shoreline awake for good.
- Quiet regions still awake run the damped sim: cheap, but not free.
- The lap is drawn, not simulated: a body floating on water asleep does not bob with it.
- Pore water (ADR 0109) goes on in asleep regions: the pass moves units between grains and takes liquid particles
  whatever the sleep, exact in units. A particle it takes changes its region's count, which wakes the region without
  disturbing it (its age goes on), so a seeping region past its window wakes quiet and damped and sleeps again; one
  inside its window runs the full sim as any other.
