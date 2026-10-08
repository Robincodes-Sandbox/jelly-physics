# 0051 The hose: the pour aimed and pressed

Status: accepted, 2026-10-08. GPU path (ADR 0035).

## Context

Robin, 2026-10-08: "instead of drop let's have a hose". Left and right arrows turn it, with a little arrow on the
cursor that starts pointing down; up and down set the pressure, how much blasts out. The nozzle is the brush size, so a
small nozzle at high pressure is an intense stream. A vertical pressure gauge beside the size, with its min and max,
the max being what the system can handle.

The pour until now was the CPU's rule (`pour_rows`): rows of the nozzle's width at a fixed rate, 60 a second at 1.5 cm,
so water left at about 0.9 m/s, straight down.

## Decision

**Pressure sets the exit speed by Bernoulli**, v = sqrt(2 p / rho), rho the material's density. One pressure drives
water faster than sand or tar. The particles leave at v along the aim; the rows come at v / s a second, the part of a
row left over carried to the next tick (`Live::jet_owed`), so mass flow is width times v at any tick rate. Each row
lies across the aim, the earliest furthest along it. A row gets its particles as `pour_rows` gives them: the same
words and seeds, and the grain, viscous, freezable and hot flags raised.

**The range is stated in water's pressure.** The gauge shows Pa for water (`Taken::rho_ref`):

- the bottom is a 0.3 m/s dribble, 45 Pa;
- the top is the fastest jet the solver carries, the smaller of two limits:
  - the speed whose CFL alone takes `HOSE_SUBSTEPS` = 4 substeps a tick (twice the two a tick always runs). That is
    28.8 m/s at 1.5 cm, about 415 kPa, a mains hose;
  - the speed at which the nozzle's rows reach `POUR_MAX` particles a tick.

Both limits come from the solver, not from taste. `hose_speed` clamps whatever it is handed, non-finite included, so
the browser cannot send a speed the substep rule has not been sized for.

The gauge has 24 steps, even in the logarithm of the pressure. A step is a share of the range, so it holds as the
nozzle and the pixel change. The default is step 6, about 490 Pa and 1.0 m/s of water, which is the old tap. The aim
turns in 15 degree steps and goes all the way round. Both are kept in the viewer's prefs.

**The tap stays the tap.** With zero pressure and zero aim, `Input` takes the old `pour_rows` path unchanged. That is
the default, so `jp budget`, `jp live`, the examples and recordings made before the hose run as they did. A recording
logs aim and pressure as two more arguments, and old ones replay with zeros.

**Viewer:**

- `hose.js` holds the state, the keys, the gauge and the arrow.
- The drop button reads "hose" on the webgpu path.
- The CPU path keeps its plain pour; the gauge is hidden there.

## Measured

`examples/tarpour`, water, 32 px nozzle, 1 s at 57 kPa (10.7 m/s), headless on the live GPU path, 400 px box centred on
200: mean x after 0.5 s is 84 px aimed at -60 degrees, 204 at 0 and 324 at +60. Substeps 2 to 3.7, 1.6 to 2.4 ms a
tick.

At 1e7 Pa, clamped to the top at 30 degrees: 5 substeps, about 35 m/s at the splash, 3 to 4.5 ms a tick with the GPU
busy elsewhere, no runaway.

In headless Chromium: the gauge reads 45 Pa to 415 kPa at 1.5 cm with an 8 px nozzle; the arrows step it without
scrolling the page; prefs keep `{aim, step}`.

A fast jet splashes up and out of the open top of the sandbox, which is how the box treats anything that leaves it.

## CPU backport

Small. `jet` is a loop that spawns particles with a velocity, and the CPU's `run_pours` spawns rows the same way. A port
adds a velocity and an aim to `Command::Pour` and moves `hose_speed` and the range below both paths (the CFL constants
are in the shared settings). Bodies are untouched.
