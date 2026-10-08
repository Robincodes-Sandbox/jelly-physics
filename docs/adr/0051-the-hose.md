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

The gauge has 24 steps, even in the logarithm of the pressure, shown 1 to 24 with "1" and "max" at its ends. A step
is a share of the range, so it holds as the nozzle and the pixel change. The default is step 7, about 490 Pa and
1.0 m/s of water, which is the old tap. The aim turns in 15 degree steps and goes all the way round, its sine and
cosine by `dmath::sin_cos` (the older `dmath::cos` is sqrt(1 - sin^2), right only within 90 degrees, and turned an
upward aim into a downward one). Both are kept in the viewer's prefs.

**The stream starts at the nozzle.** A tick's rows are placed one tick of travel behind where they would sit, since
the tick's substeps carry them that far: at 28.8 m/s the stream otherwise began 32 px out from the nozzle.

**The tap stays the tap.** With zero pressure and zero aim, `Input` takes the old `pour_rows` path unchanged. That is
the default, so `jp budget`, `jp live`, the examples and recordings made before the hose run as they did. A recording
logs aim and pressure as two more arguments, and old ones replay with zeros.

**Viewer:**

- `hose.js` holds the state, the keys, the gauge and the arrow.
- Left and right turn it, up and down press it. While the hose is the tool, A, D, W and S do the same (W otherwise
  picks draw).
- The cursor carries the arrow, longer with the pressure, and a small gauge right of the nozzle outline.
- The drop button reads "hose" on the webgpu path.
- The CPU path keeps its plain pour; the gauge is hidden there.

**The guard knows the hose.** The viewer pauses when matter stays past 30 m/s for half a second (ADR 0041's runaway
guard). A full jet runs 30 to 36 m/s and splashes to 40, so every sustained blast paused the run, which looked like a
hang. Matter's limit is now 30 m/s and `SPLASH` = 1.5 times the hose's top speed added in quadrature: 52.6 m/s at
1.5 cm, about 8 substeps, far from the 64 at which the instant `BLOWUP_M_S` guard sits. Bodies keep 30 m/s.

**Kept per material** (Robin, 2026-10-08). The nozzle's size and the pressure step are remembered for each material
the hose last poured, by name, and come back when it is picked again; a material never used takes over what was in
use. The aim is shared. Sizes chosen in the draw and erase modes do not touch the hose's. Stored with the rest of the
prefs (`hose.kept`). The nozzle tops out at 64 px (Robin, 2026-10-08); the other tools keep the sizes to 128.

**A round eraser on the GPU** (Robin, 2026-10-08). The eraser used to reach the GPU as the bounding box of the tick's
brush rows, so a round brush took out a square of matter. A tick now carries up to 1024 rectangles with their bounds
(`live/edit.rs` `eraser`, `pour.wgsl` `erased`); past that, each further one widens the last. A shift-erase from the
hose or heat tool is round, and the outline shows it.

## Measured

`examples/tarpour`, water, 32 px nozzle, 1 s at 57 kPa (10.7 m/s), headless on the live GPU path, 400 px box centred on
200: mean x after 0.5 s is 84 px aimed at -60 degrees, 204 at 0 and 324 at +60. Substeps 2 to 3.7, 1.6 to 2.4 ms a
tick.

At 1e7 Pa, clamped to the top at 30 degrees: 5 substeps, about 35 m/s at the splash, 3 to 4.5 ms a tick with the GPU
busy elsewhere, no runaway.

In headless Chromium: the gauge reads 45 Pa to 415 kPa at 1.5 cm with an 8 px nozzle; the arrows step it without
scrolling the page; prefs keep `{aim, step}`.

A fast jet splashes up and out of the open top of the sandbox, which is how the box treats anything that leaves it.

After the aim and placement fixes (`examples/hosetrace`, `tarpour`): straight up at 2 kPa leaves at +1.84 m/s, where it
left at -2.16; at 57 kPa every particle is rising after 0.5 s; -60 and +60 degrees give mean x 87 and 321 about 204.
At full pressure the stream's near end sits at the nozzle up or down (156.4 px both), where it began 32 px out.

The full blast in Chromium on Metal, 8 s at three aims: never paused, matter at most 36 m/s, 4 to 5 substeps. Frames
of 20 to 58 ms with the GPU at 83 % from another tab; headless the same blast is 2.6 ms a tick, flat at 22k particles
for 12 s.

## CPU backport

Small. `jet` is a loop that spawns particles with a velocity, and the CPU's `run_pours` spawns rows the same way. A port
adds a velocity and an aim to `Command::Pour` and moves `hose_speed` and the range below both paths (the CFL constants
are in the shared settings). Bodies are untouched.
