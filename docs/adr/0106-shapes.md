# 0106 Shapes: packed, warmed, dropped or hung

2026-11-06, shapes, pixel-game-4#245 (related #52, #198, #224, #246). Builds on ADR 0102 (compaction) and the
platforms branch's held ground (#224).

Robin, 6 Nov (typed): "ability to draw shapes of materials - and specify compactness (from a min max range of what's
possible for that material) also ability to specify that as a gradient so e.g. center = some compactness value, outer =
some lower value (center can't be less compacted? or maybe make it so) - these shapes should drop as soon as they're
drawn. can be e.g. SVG, circle tool, square tool, polygon tool". Then: "also choice of whether shape should hang in the
air until parts of it damaged (loose parts, particles fall)", and "also let me set the temperature of the material and
again option to set temp at core and outer".

## What a shape is

A mask of world pixels (`jp_sim::shape::Mask`: a circle by pixel centres within r, a polygon by the even-odd rule at
pixel centres, or bytes from the page's rasteriser) and a `Spec`: compactness and, optionally, temperature, each a
`Gradient` from the centre to the edge. One command, `Command::Shape { material, mask, spec, hang }`, on the CPU; the
same plan placed through `Live::place_shape` on the GPU.

## Compactness: more particles per pixel

Compactness is a share `f` of the row's range, `rho(f) = rho_row + f (rho_dense - rho_row)` with `rho_row` the row's
`density_kg_m3` and `rho_dense` its `dense_density_kg_m3`. Only a row that compacts under ADR 0102 takes it: a grain
with a compression index and a dense density above its loose one. Every other row reports why not (a liquid does not
pack; a solid is laid at its own density; a grain without a compression index does not pack), and the panel greys
the control with that reason.

Each particle keeps the row's own mass, so mass stays exact. A pixel at density `rho` holds `rho / rho_row` particles'
worth of the row, and each particle's `dilation` is `ln(rho_row / rho)`: it claims `s^3 rho_row / rho` of volume, which
is what ADR 0102's occupancy counts. The ratio is not a whole number, so particle counts are error-diffused over the
mask in serpentine order: the shape's total is the density integral to within one particle, and each pixel's count
is the integral up to it rounded. Particles in a pixel sit at fixed sub-pixel spots (`shape::spots`). On the GPU the
dilation is written into `Part.r` as `taken.parts_of` writes a compacted grain's, so the two paths carry the same
state.

The alternative, one particle a pixel with a heavier mass, was rejected: ADR 0102 already carries density as a particle's claimed
volume at the row's mass, and a heavier particle would be a second kind of grain that every mass and heat sum would
have to know about.

The ranges in data/materials.toml today, loose to dense in kg/m3: sand 1600 to 1700, gravel 1800 to 2000, soil 1300
to 1600, loose soil 1200 to 1600, snow 210 to 830, flour 550 to 847. Every liquid and solid is fixed at its own
density, and the panel says why.

## The centre and the edge

The centre is the maximum of the exact Euclidean distance transform of the mask (Felzenszwalb and Huttenlocher), and
the depth of a pixel is its distance over that maximum: 0 at the edge, 1 at the centre. A gradient's value at depth
`u` is `edge + (centre - edge) u`, linear; `Gradient.falloff` is an enum with one member so a curve can be added
without changing the command. Either order works and neither is clamped against the other; the page starts a split
gradient with the centre denser.

## Temperature

A shape's temperature is a gradient on the same depth, clamped to the heat tool's range (`settings.heat.tool_min_c`
to `tool_max_c`), which is what the temperature bar (#198) already uses. It is not clamped to the row's form: a
particle placed past its melting or boiling point takes the enthalpy that temperature means (`shape::enthalpy_at`,
the same formula as pour.wgsl's `spawn_h`), and the ordinary heat tick changes its phase on the first tick. Snow at
20 C melts on arrival. That is the physically honest outcome of putting something there at
that temperature, and it keeps the heat total exact. The panel says "melts on arrival", "freezes on arrival" or
"boils on arrival" when a chosen temperature does that. With no temperature set, a dropped shape takes the
temperature bar's (the spawn temperature, NaN to the GPU) and a hung one its row's own, written down so that a release
later does not pick up whatever the bar says by then.

## Drop

A dropped liquid or grain shape spawns at rest in one tick. pour.wgsl knows a shape's particles by `SHAPE_MARK`
(3e38) in `cu.y`: it zeroes the affine terms, sets the enthalpy from `cu.x` (the temperature, NaN for the spawn
temperature, tested by bits since `x != x` can be folded away), and leaves them out of the pour's volume source for
full cells, since a packed shape is not a pour into a full cell. `POUR_MAX` went from 4096 to 65536 so a shape lands in
one tick; a shape of more particles than that is placed over several ticks and opens gaps as the first part falls.

A dropped solid keeps its current behaviour, pixel-game-4#52 not reopened (Robin, via the coordinator). Robin, 6 Nov:
the 3 Nov drop explosion was a solid, a drawn block of wood dropped as a body, and he does not think it affects shapes
of material. So a dropped solid shape is one rigid body, as the body tool draws it (`Sim::add_shape`). Whatever #246 finds about drawn solids applies to it.

The dropped-shape energy check is an ordinary case, not a gate: `shapes/drop-sand` lets a dense sand circle fall
from rest and holds its fastest particle under free fall, 0.52 m/s by 0.05 s and 4.12 m/s by 0.4 s. It passes on both
paths, and the GPU test `gpu_shapes` reads the fastest grain one tick after a live placement at exactly g dt
(0.1635 m/s): there is no spike at commit.

## Hang

Only a grain hangs. A hung shape is anchored world pixels of its own row: each column's lowest pixel is
`FLAG_ANCHORED` (a root), the rest `FLAG_ANCHORED | FLAG_HELD`, so the platforms branch's hold (#224) passes support
up through them. Each hung pixel carries the particles its plan made, kept in `Sim.hung`, so that when it lets go it
becomes exactly those particles, at their dilation and temperature.

"Disturbed" is defined physically, as losing support on the hold path: a cut (the eraser, which becomes
`Command::Cut` while anything is hung), a game break or a blast that removes held pixels runs `Sim::detach`, and every
hung pixel no longer connected to a root falls as its particles. A pixel still supported stays. Nothing else
disturbs it: no timer, no contact threshold. `shapes/hang-sand-cut` holds 1264 px for 10 s and then releases exactly
the 258 above a cut slot, their mass to 1e-4.

A liquid does not hang: it has no strength to hang by, and the panel says "nothing holds it up". A solid on hang is
fixed ground where it is drawn, which is what drawing a solid already makes.

On the GPU a hung shape is ground (`strike::ground`), so it has no heat of its own until it is released; painting it
over particles removes them, as painting ground always has.

## Cases (data/cases/33-shapes.toml)

Run with `jp cases shapes` and `jp cases shapes --gpu`; the two paths give the same verdicts, and gradient-snow's
WRONG values agree to 0.01 kg/m3 (774.67 and 516.05 on the CPU, 774.68 and 516.04 on the GPU).

| case | what it holds | result |
|---|---|---|
| shapes/circle-snow-half | snow at 50 %, 520 kg/m3 (210 to 830), mass by count | PASS |
| shapes/circle-snow-dense | snow at 100 %, 830 kg/m3 | PASS |
| shapes/circle-sand-dense | sand at 100 %, 1700 kg/m3 | PASS |
| shapes/gradient-snow | snow dense at the centre, loose at the edge, banded by depth | WRONG, below |
| shapes/temp-core-shell | gravel 400 C core, 0 C shell, heat total 5307120 J | PASS |
| shapes/drop-sand | dense sand from rest: fastest under 0.52 m/s by 0.05 s, 4.12 m/s by 0.4 s | PASS |
| shapes/hang-sand-cut | 1264 px held 10 s; a cut releases the 258 above it, 966 stay, mass 1.3932 kg | PASS |

`shapes/gradient-snow` is WRONG as of 6 Nov 2026: the middle band reads 774.7 against 778.4 to 783.7 at the first
read and the next band out 516.0 against 517.4 to 522.6. It is not the spawn: the plan lays every band inside its
range (`shape::tests::a_gradient_plan_lays_the_profile`), and with `matter.density_correction = 0` the profile holds
at 259.5, 521.4, 779.8, 519.9, 260.5. With the correction on, the dense core spreads outward about 5 kg/m3 a tick
with gravity off, while a uniform dense circle holds. The correction moves particles from denser cells toward
less dense ones inside a solid-filled region, which a gradient has by design. Left WRONG and ticketed rather than
banded.

## The viewer

Draw mode has a panel under the temperature bar: pen, circle (press the centre, drag the radius), rect (corner to
corner), polygon (click points; the first point again, a double-click or Enter closes; Backspace takes a point back,
Escape drops it) and svg (paste a path's d or a whole SVG, or load a file; size 12 to 256 px on its larger side; click
to place). Then drop or hang, the packing as a percentage with kg/m3 beside it, the temperature (GPU only; the CPU
path has no heat), and centre/edge, which splits both. The preview is the draw stroke. The pen draws as before and
ignores the panel; while a shape kind is picked the draw tool keeps a liquid or grain rather than handing it to the
hose. A report line gives what was made: particles, pixels, kg against the density integral's, the temperatures used.
Recordings log and replay shapes.
