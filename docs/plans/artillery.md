# Material weapons and artillery aim (pixel-game-4#265, #266)

Branch `artillery` (from `arsenal`: toyscale + hits). #265: *"allow tanks, weapons etc to fire streams of material as
well as blobs of it as e.g. weapons"*. #266: *"allow setting strength and trajectory then fire"*. Related: #191 (lava
sprayer), #130 (guns aim like the hose), #234 (control selector).

https://pixel-game-4.projects.localhost/b/artillery/?scale=10&start=tankfield

## Design

### Material rows (#265)

- Two new row kinds in data/mounts.toml beside the gun rows: `row = "stream"` and `row = "blob"`, with `material`
  (a palette name, or `"palette"` for the material the page has selected), `speed_m_s`, and `width_px` (stream) or
  `blob_kg` (blob). Speeds and masses are given at the reference 1.5 cm pixel and go by guns.toml's laws at world
  scale k (speed sqrt(k), mass k^3), so a clump is the same pixels at every scale and flies the same arc in pixels.
- **The matter is the GPU's.** jp-gpu `Live::stream` and `Live::blob` (live/emit.rs) build the particles on the CPU,
  as the hose builds its rows, and queue them with the pour's candidates (`placed`, offered next tick). Every
  particle is tested before it is queued with the pour kernel's own refusals (outside the grid, in ground) plus the
  caller's (in a body), and against the capacity, so what the books count is what the GPU takes. A blob is refused
  whole if any of its pixels is not open. Each call returns `Emitted`: count, mass (sum of rho_ref (1 + d) s^3, the
  beans' densities included) and momentum (sum of m v), f64.
- **A blob flies as matter**, not as a body that breaks on contact: N particles at the N pixel centres nearest a
  centre one radius plus a pixel ahead of the muzzle, all at the muzzle velocity. Simplest, and exact by count: the
  particles are the clump from the first tick, nothing to convert. The chosen mass is rounded to whole particles; the
  mass reported is the particles'.
- **A stream** is the hose's law (`jet`) from the muzzle along the bore: rows owed at speed / s per second with the
  part of a row carried per stream (keyed by host), `width_px` across, each row placed ahead of the muzzle by its
  share of the tick so the stream starts at the muzzle and never inside the barrel. Held: the shell emits it every
  tick the trigger is held (`vehicle_hold`), so the mass flow is speed x width x rho per tick, not per frame.
- **Speeds are the hose's ceiling at most** (`hose_vmax`: 4 substeps by the CFL, POUR_MAX offers a tick); the
  substep cap is not touched. The emitting tick's substeps are sized for the speed handed over, as the hose's are.
- **Recoil**: the host's gun takes back exactly the emitted momentum. The matter is slice-native (a particle is
  rho s^3 of a slice one pixel deep) and so is the vehicle's body (its mass x share), so the impulse is -p, not the
  -p x share a round's 3D momentum takes (`mounts::recoil_matter`).
- Rows on the hosts: tank `lava sprayer` (stream, #191) and `mortar` (blob, palette); turret and range `hose`
  (stream, palette) and `blob` (palette).

### Power and the preview (#266)

- **Power** is a factor 0.1 to 1 on the muzzle speed of the selected row, per mount, like a propellant charge (a GAME
  CHOICE): a gun row's speed (its propellant x power^2, the gas going as the energy), a stream's and a blob's speed.
  Power 1 is the existing path bit for bit. The laser has none.
- **Angle** is the lay, as now: the pointer's aim point or up/down at the lay rate.
- **The preview is the next shot**, flown ahead by the same code: jp-play `Play::preview` fires the row into a
  scratch flight with a copy of the draws (the spread and jitter the next shot will draw, if nothing else draws
  first), sets the host as `host_fire` does, and steps it with `fly`'s own step against a read-only view of the world
  (`Ghost`: reads pass through, every write is refused and marks a contact). The arc ends at the first contact (a
  write, a non-empty cell on the step's segment, a body met), out of the world, or at the round's life. Same
  gravity, same drag (none in air for rounds, the finned rows' aero), same tick.
- **A blob's or a stream's arc** is the matter's law: per tick, gravity then the step, no drag in the grid; above the
  grid (the overhead band, ADR 0078) Newton drag v / (1 + kd |v| dt) with the solver's kd; ends at the first
  non-empty cell at the clump's leading edge.
- Wind is not in the preview (finned rows feel it, ADR 0099); none in the tests.

### Controls

| | keyboard | pointer | pad |
|---|---|---|---|
| angle | up/down (w/s) lay | aim point | right stick |
| power | `-` / `=` (10% steps), shift for 1% | wheel over the world | d-pad up/down |
| fire | space, F (stream: held) | click (stream: held) | RT (held) |
| weapon | Q/E, digits | | RB/LB |

Power and the arc show in the sight: the arc as a dotted line from the muzzle, the numbers (angle deg, power %, speed
m/s, a blob's kg) in the HUD.

### Tests

- Recoil = momentum out to 1e-3: jp-play (`recoil_matter` on a tank and a turret, gun-assembly momentum against the
  books), and on the GPU (crates/harness/tests/gpu_emit.rs: the particles' sum of m v read back after a tick in zero
  gravity against `Emitted`).
- Blob mass in the world = mass fired: the GPU's count and the read-back particles' mass against `Emitted`, exact.
- Preview against the landing, no wind: rounds in jp-play (a test world with a floor: the preview's end against the
  fired round's first contact); a blob on the GPU (the clump's centre of mass per tick against the arc, time matched,
  and where its first particle lands against the arc's end). Tolerance: 2 px or 2% of the range.

## Status

- Plan written. Nothing built yet.
