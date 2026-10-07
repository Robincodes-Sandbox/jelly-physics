# 0034 Tools: pour, place, drop; an expressive pointer

Status: proposed, 2026-10-07. Waits on Robin for the verbs and the gestures.

## Context

Robin, 2026-10-07, after the GPU picture matched the CPU's:

- "implement the 10 we had in cpu mode", meaning every material on the GPU path, which is water only today;
- for stone, a press drops a small pebble, and holding grows it to a stone, a rock, a boulder, up to a sensible limit,
  so that later we can see rocks embed in cohesive matter. Objects and fundamental matter stay distinct;
- a draw mode: draw rock and it sticks in place. The same works for lava or ice, which then drip or flow from where
  they were drawn rather than falling as a stream. Probably no dropping for metals;
- "how best to build this UI as a very expressive interface".

Brief 8.1 already has pour, drop ("grown while the button is held ... a modifier anchors it as ground"), erase,
inspect and explain. This ADR picks the verbs and the gestures.

## Robin's reshape (2026-10-07, built)

- **Two modes on the left, each with its own material list:** drop and draw. "Place" is gone as a separate verb.
  Drop pours liquids and grains and drops objects. Draw has its own brush size and shape (circle or square for now).
- **Draw is a pen.** "once drawn, that material acts like that material, e.g. you can draw sand but as soon as
  you've finished the stroke it acts like realistic sand". The stroke holds still while the button is down, shown on
  an overlay, and becomes its material on release.
- **Structures are built, not drawn as ground.** "if we want structures, you have to build an actual structure ...
  build a rock pillar, put a platform on it". So a drawn solid becomes a body shaped like the stroke. Until bodies
  run on the GPU, a drawn solid is ground on both paths, and the hint says so.
- **The platform reacts.** "if you pour a stream of water on one side, it dips due to the force etc, and what it's
  sitting on might tilt too. unless it's sitting in a bed of sand for support". This is two-way coupling between
  bodies and matter, planned in ADR 0036.

Built in `public/viewer/tools.js`: the brush rows, the stroke, the overlay. Q and W switch modes. The table below
is the earlier proposal, kept for the drop sizes and the gestures.


The material is the noun and the tool is the verb. Each family has a default verb, and any material can be placed.

| verb | what the pointer does | liquids | grains | solids |
|---|---|---|---|---|
| **pour** | a stream from the pointer at a rate, as particles | default | default | no |
| **place** | paints where the pointer is, at rest, and it stays where it was painted | matter at rest, which then flows: lava oozes, water slumps | a block that slumps or stands by its own cohesion: soil holds a cliff, sand runs | fixed ground |
| **drop** | press for a pebble, hold to grow it, release to let it go | no | no | default |

Drop sizes are exponential in the hold, because sizes span decades. At 1.5 cm a pixel:

- a pebble is 3 px (4.5 cm), the press;
- a stone is 8 px (12 cm) at about 0.6 s;
- a rock is 20 px (30 cm) at about 1.3 s;
- a boulder is 48 px (0.7 m) at about 2 s, which is the cap.

The size doubles every 0.45 s. The outline is an irregular round, seeded by position and tick, so two stones never
match. It is a pixel mask like any body (ADR 0017), and its contact shape is the mask's rectangles. While the button
is held, a ghost of the mask follows the pointer. On release the stone takes the pointer's velocity, so a flick
throws it.

Metals, when they exist, are place only.

### Gestures

The aim is that the gesture itself carries the physical quantity, so the hand learns the toy rather than a menu:

- **Hold time** sets size (drop) or the amount poured.
- **Pointer velocity at release** throws a dropped stone. While pouring, it is the jet's velocity, capped as now.
- **Pen or force-touch pressure** (`PointerEvent.pressure`, 0.5 on a mouse) scales the pour rate and the place brush.
  A mouse loses nothing by it.
- **The wheel** sets brush size. The cursor is a ghost of exactly the pixels the next tick will touch.
- **Shift** erases, as now. **Alt** makes a drop anchored, as brief 8.1 has.
- **Lines:** shift-click after a stroke draws a straight wall or ramp from its end.
- **Fill to here:** in place mode, double-click inside a basin and the liquid fills it up to the clicked height.
  This is a flood fill bounded by ground, computed on the pixels. It is the fastest way to set up a lake behind a dam.

### Time and state

Time and state are part of the interface in a physics toy, and the save format already carries the state:

- **Space** pauses. **Period** steps one tick. **Hold comma** runs at a quarter speed, for watching a splash.
- **Rewind:** the last 20 s as saves every half second, about 50 kB each when mostly settled, and a scrub bar.
  Scrubbing back and changing one thing is the most expressive move a toy like this has.
- **Undo** is the same ring.

### Reading

Hover shows brief 8.1's inspect line: material, velocity, pressure, family state. Holding I shows explain, built from
the matter probe that `jp flow` records (ADR 0033).

### Layout

Keep the current terse strip:

- the palette as material chips with a family letter;
- three verb buttons beside it, with keys Q pour, W place, E drop, and 1 to 0 for the materials;
- the inspect line along the bottom.

Nothing floats over the scene except the ghost cursor.

## On the GPU path

Today the GPU path is water only, and the palette hides the rest. Families are ported in ADR 0032's cost order. Each
step is judged by `jp twin` and the CPU bands, and the palette offers what the active path supports:

1. Place for water and ground: the solid pixels and the cells they make are re-uploaded, the look's terrain table
   is updated, and any particle left inside new ground is removed. This is cheap, and drawing ground works at once.
2. Liquids of several densities and viscosities: brine, oil, crude and lava (ADR 0032 step 2). The projection
   weights each face by its density, and crude's and lava's viscosity needs an implicit solve.
3. Grains: sand, gravel, soil and snow, with the frictional model of ADR 0020. Its red-black sweep (ADR 0028) is
   already in a GPU-shaped order.
4. Bodies: rapier stays on the CPU. Bodies are written into the GPU grid as moving solids each tick, and the matter's
   forces on them are read back one tick late, as ADR 0029 does on the CPU.

Step 1 is done (2026-10-07). `Live::set_ground`, `erase` and `place` (`crates/gpu/src/live/edit.rs`,
`ground.rs`) change the solver's terrain and the picture between ticks, and the leavers in `pour.wgsl` take out
matter inside new ground or under the eraser. The viewer draws rock, wood and brick as ground on the GPU path.
Right-drag erases, as on the CPU, and alt-drag pushes. `tests/gpu_ground.rs` checks the edits:
- placed water is one particle a free pixel;
- nothing is left inside drawn rock or an erased square;
- the picture differs from `jp_render::render` of the same world in 0 pixels.

The new tools land on the GPU path only (ADR 0035), as each family arrives there. They are written against the path-agnostic surface
(`paint`, `erase`, `place`, `pour`, `push`, and `stone` to come). The CPU sandbox can then take each tool as viewer code,
plus `Command::Stone` in `jp_sim`. Any decision a tool needs, such as the stone's mask, is made in `jp_sim` or
`jp_bodies`, never in `jp_gpu`.

## Consequences

- One new command, `Stone { material, centre, diameter_px, launch }`, which builds a seeded round mask and goes
  through `Bodies::add`.
- The place verb for liquids and grains uses `Fill`, which already turns loose matter into particles at rest.
- The viewer gains a verb state. The pointer handlers stay event driven, as brief 8.1 requires.
- The rewind ring costs memory in proportion to activity, because settled tiles compress well. A soft cap on its
  size is a setting.
