# 0050 Hinterland: depth behind the glass

Status: proposed, 2026-10-08; not built. A feature branch `hinterland` when Robin calls it. GPU first (ADR 0035).

## Context

Robin, 2026-10-08: everything in the sandbox lives between two sheets of glass. A wave is as wide as the box, so it
leaves a hollow under itself that a wave in open water would fill from the sides; a pour of sand stacks as a wedge, a
cutaway with nothing to roll down behind it, and a pour fills the box faster than a heap in a room would. He wants
three to five layers one behind the other, in parallax: the front layer is the simulation as it is now, the layers
behind take some of its matter and do a restricted, cheap version of its physics, so a wave reads as a 3D wave and a
heap as a 3D mound, while most of the matter stays against the front and the view stays a cutaway. Not a 3D solve.

The name: the hinterland is the country behind the front, which is what these layers are. The front stays the game;
the hinterland is where its matter goes when there is room for it behind.

## Decision (proposed)

**The front is unchanged.** Layer 0 is today's simulation, particles and grid and bodies, bit for bit. With the
hinterland off, every hash and case is the same; that is a test.

**The hinterland is a depth-averaged world on a coarse (x, z) grid.** Behind the front, K - 1 layers (K from 1 to 5,
a compile-time ceiling of 5) of columns, one per front column or per 2 px, each holding what is in it as heights, not
particles: per material family a height h(x, k) and, for liquid, a depth-mean velocity. The layers are a distance dz
apart in depth; the box's depth K dz is a length in metres in the settings, the one knob, and every exchange follows
from it by the same laws the front uses, so the "share that goes back" is not a constant but a consequence.

- **Liquid: shallow water (Saint-Venant) on the (x, z) grid.** Each column carries h and the discharges q_x and q_z
  on its faces; momentum by -g h grad(eta), the free-surface height eta = bed + h, with friction from the liquid's
  viscosity (the lubrication wall stress, 3 mu u / h, as the front's films use). A wave in the hinterland travels at
  sqrt(g h) in both directions. Row 0 of that grid is the front: its eta is the front's surface per column (the top
  liquid particle, depth-averaged over the front's slab), so a crest at the front drains back and a trough fills from
  behind at the transverse wave's rate. That is the hollow filled.
- **Grains: a slope-limited heightfield.** Each column a heap height per material; between neighbouring columns, in x
  and in z, a flux only where the slope is past the material's angle of repose, proportional to the excess (the
  BCRE thin-layer model of a surface avalanche), using the repose angle the front's Mohr-Coulomb yield already
  measures. A grain arriving on the front heap where the layer behind is lower by more than dz tan(phi) rolls back;
  where it is not, it stays. So a heap grows a mound behind it while it is steep, and stops feeding it once the
  shoulders are at repose; the front keeps most of the pour because the hinterland only takes its slope's excess.
- **Mass is exact.** Matter crosses between the front and row 1 in whole particles: an integer accumulator per
  column counts the transverse flux in particle masses; at a whole one the top particle of that column leaves the
  front (its mass into h, its heat with it) or one is emitted at the column's surface with the column's velocity.
  Deterministic: no draws, an order fixed by column index. A conservation band covers the sum over all layers.
- **What stays at the front.** Bodies, structures, solids drawn in place, gases and fire: the first version leaks
  only liquids and grains. A body floating at the front sees the front only.

**Drawing.** Back to front: each layer k offset by parallax k * s * camera, slightly smaller, darker and bluer with
depth (the look decides how much). The camera is fixed slightly above the box by default; the mouse on desktop and
the gyroscope on a phone (`phone.js`, DeviceOrientation) move it a few pixels. Liquid's surface is joined across the
layers into one lit sheet: a triangle strip over (x, z) through eta(x, 0..K), normals from its slopes, shaded as the
front's water is, so the top of the water recedes into the box. Grains are not joined: a hinterland column draws as
pixels of its material up to its height, coloured by a hash of (x, y, k) so a mound has texture, one pixel a pixel.

**Cost.** K - 1 rows of W columns: 4 x 816 columns at 1.5 cm, about 3,300 cells, a handful of dispatches at the
tick's rate with its own CFL substeps (sqrt(g h) at a metre of water is 3 m/s, 1.5 cm cells, so dt under 5 ms). A
guess of 0.1 ms simulated and 0.2 ms drawn, against the 0.3 ms reserve in `data/budget.toml`; measured by
`jp budget` before anything is allocated, and taken from the reserve or a cheaper line in the same commit (ADR 0040).

**Hang safety.** Every loop over layers has the ceiling 5; the CFL substeps a fixed ceiling; heights and velocities
clamped finite before they go to the GPU (`docs/learnings/gpu-hangs.md`).

## Stages

A. **The look first, no physics.** The hinterland rows mirror the front's column surfaces, low-passed and delayed
   with depth, drawn with parallax and the joined water sheet. A filmstrip for Robin (dam break, a pour of sand, a
   wave in the sandbox) decides the look and the layer count before anything is built on it.
B. **Liquid.** The shallow-water rows and the exchange with the front. The hollow is measured: air cells under the
   front's surface after a dam break, with the hinterland on and off.
C. **Grains.** The slope-limited heap and the leak from the front heap.
D. **The camera:** mouse and gyroscope parallax, the phone's slide-in menu getting a depth toggle.
E. Later: heat in the hinterland (a column temperature, conducted with the front), bodies sinking into it, gases.

## Verification

- K = 1: every case and hash unchanged, native and wasm.
- Mass: the sum over front and hinterland exact in integer units through a dam break and a pour, per material.
- Shallow water: a transverse slosh across the layers at the period 2 K dz / sqrt(g h) for the first mode, within
  the grid's band; a crest at the front decaying at that rate; total energy never rising.
- Grains: no hinterland slope steeper than the material's repose at rest; the share of a pour that goes back matches
  the geometry (a heap's shoulders at repose behind a front heap of height H hold sum over k of (H - k dz tan(phi))
  in each column, where positive), within the heap's band; the front heap rises at the rate left.
- The look: filmstrips at each stage that changes it; Robin's call.

## CPU backport

The hinterland is arrays of columns, not particles, so it ports as plain loops: the shallow-water step, the avalanche
flux and the exchange rule live as shared functions in `jp_world` called from both paths, the GPU's WGSL a
transcription of them. The CPU reference stays deterministic (fixed column order, integer accumulators). A row in
`docs/backport.md` when stage B lands.

## Questions for Robin

1. Three layers or five to start (the cost is small either way; the look decides).
2. A fixed camera slightly above, or one that moves with the mouse and the phone's tilt.
3. Whether objects should ever go back (a body that falls behind is out of reach of the tools).
