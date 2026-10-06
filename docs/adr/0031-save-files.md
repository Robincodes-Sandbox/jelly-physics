# 0031 Save files and the profiler

2026-10-06. Accepted.

## Context

Robin wants to save the state he is looking at to a file, and hand it over so it can be reloaded and questioned. The
same file is the way to profile a state he found, such as a full tank whose tick time doubles, without having to
reproduce it.

## Decision

- **A hand-written little-endian binary file, `.jpstate`.** No dependency: `jp_base::bytes` holds the writer and a
  reader that checks every length against the bytes left. TOML and JSON (ADR 0003) are the wrong shape for 100k
  particles by 16 fields. A full tank is about 10 MB.
- **The layout:**
  - magic `JPSTATE\0`, `SAVE_FORMAT` (1);
  - `PHYSICS_VERSION`, scene index and name, pixel size, tick;
  - seed, outflow;
  - material names, checked against the build's table;
  - every chunk's pixel arrays and every particle field, in storage order;
  - the friction's warm start (ADR 0025);
  - bodies by id, mask and pose;
  - the pours, pushes and hand hold still running.
- **Loading rebuilds the sim from the header's scene and pixel size** with `new_sim`, then `Sim::restore` replaces its
  state. A save at another pixel size, with other materials, or damaged, is refused with the reason. An older
  physics version loads, and `jp state` says so.
- **Exact for matter.** A restored sim hashes as the saved one did, and it steps on bit for bit (`tests/save.rs`, 90
  ticks). Bodies come back in pose, but rapier's contact caches do not, so a body's later steps are close, not exact.
- **The profiler.** One metrics row per tick (`jp_harness::metrics::COLUMNS`), the same in the browser and natively:
  - particles made by commands, woken, settled, and leaving the world;
  - settled, ground and loose pixels;
  - substeps, PCG iterations, grid cells;
  - the particles' height range, mass in particles, pixels and outflow.

  Phases are timed by an optional `fn() -> f64` clock on `Sim` and `MatterSolver`, set only by `jp state`. The
  results never read it, so the CPU reference stays clock-free (ADR 0004). The browser records rows with the tick's
  ms, but not the phases: that would add a wasm import to both builds.

## Use

- **Viewer:** `save` downloads `jp-<scene>-t<tick>.jpstate`. `load`, or dropping the file on the view, restores it.
  With `?metrics=1` there is a chart under the view, a line of current values, and `csv` for the last ten minutes of
  ticks.
- **Native:** `jp state <file> [--run s] [--every n] [--csv out] [--frame out.png] [--save out]`.
