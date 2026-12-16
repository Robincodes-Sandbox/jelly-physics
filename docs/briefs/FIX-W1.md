# FIX-W1: water in front of objects (the close plane)

From Robin's voice note, 16 December 2026 14:52 (`~/Notes/voice/2026-12-16-145206/note.md`, 111 frames). He was
pouring water around the lava cube in http://127.0.0.1:8796/b/controls/?setup=@chamber at LOW.

## What he saw

1. **The line across the block.** Where the water level crosses the front of the cube, it draws a straight, patchy
   line full of little flecks. "I want that to be like a continuation of the wave... smoothed out so it's smooth
   like water." When water is removed, that line "just jumps from one side to the other".
2. **Slow flow past the object.** Removing water on the right, it does not run back quickly from the left. "In
   reality, there'd be a fairly big space [between] the closed wall and the object. So liquid would flow rapidly
   from one side to the other."
3. **Water poured on top vanishes.** He understands it drains down the side and likes that, but "it needs to look
   like it's actually draining downside... at the moment there's a line that doesn't connect to the water." Simulate
   the drops falling down the side.
4. **Holes and tunnels.** Pouring a lot of water opens holes under the surface "as if it's a 2D plane". "Imagine
   that's like two meters deep, the front and back... you would introduce some air underneath the water, but it
   wouldn't be like a tunnel."

## His decision

"Let's actually simulate the close plane... I'm sure you could connect it up somehow... you need to assume depth."
And: "think on it neatly, all the different materials and how they interact with this water."

This narrows the CLAUDE.md rule that depth is render-only: the strip of water between the front wall and an object
becomes simulated and connected to the main grid. Play stays 2D. Record the decision in Learnings once the design
is settled.

## Do

1. A short design note first, `docs/design/close-plane.md`: how the front strip is represented (a coupled thin
   layer, per-column depth, or other), how it exchanges mass with the main grid at each object edge, how poured
   water reaches it, how air under water is shown without tunnels, and how each material class behaves there
   (liquids, powders, gases, viscous, fire and lava, solids). Mass stays exact and deterministic. Cheats are allowed
   where the result reads right (CLAUDE.md), labelled as cheats.
2. Build it. The front-face waterline renders as the continuation of the main surface, smooth and moving as one
   wave; flow round an object is as quick as the open gap implies; water draining down a side is visible and
   joined to the body; no 2D holes through deep water.
3. Measure from recorded series, not screenshots alone: the front waterline height against the main surface per
   column over time (no step, no fleck), the time for the left side to refill after removing water on the right,
   with and without the cube, mass per tick, frame time at HIGH and LOW. Shot pairs before and after at both
   qualities.

Existing suites stay green (native, viewer, Workshop); #454 stays separate. Receipt
`docs/receipts/FIX-W1.json`, commit and push each step. Do not deploy.
