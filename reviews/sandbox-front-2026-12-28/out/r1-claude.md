# Sandbox front: round 1, Claude

## The ten obvious answers, not used below

1. A ring or circle cursor at brush size, tinted with the material colour.
2. A see-through ghost of the brush shape at the pointer.
3. Pinch to resize.
4. Mouse wheel and `[` `]` to resize, offered as the whole answer. I keep them as the desktop shortcuts.
5. A vertical size slider on the screen edge, or small / medium / large dots.
6. A fixed offset that puts the pour point above the finger, or a magnifier bubble.
7. Long-press for a radial menu of tools and sizes.
8. A scrolling strip of colour swatches along the bottom with the chosen one outlined.
9. A chip or sentence reading "Water, pour, 24 px".
10. A ready-made scene playing on arrival, with the heading and text in a drawer or below the fold.

## Terms used below

- **Loaded thing**: whatever the next press will use, including "nothing" (erase), the hand (push) and the spark.
- **Width**: brush width in CSS pixels, from 3 to a quarter of the screen (97 px on a 390 px phone).
- **Pour point**: the spot in the world where matter appears.

---

## 1. The landing surface is marked before anything falls (A)

**Hand and eye**
1. The pointer moves over the world with no button down.
2. For every column inside the brush width, the page looks straight down from the pour point to the first occupied cell.
3. The top two cells of that surface change to the loaded material's lightest and darkest tones, alternating cell by cell. The strip follows the real terrain: over a dune it bends, over a bucket part of it drops to the bottom.
4. Press: matter falls onto the strip. The strip stays on during the pour and climbs as the heap grows.

The strip's length is the width, its colours are the material, and its place is the result. The alternating light and dark cells keep it visible on snow and on coal. For gases the look goes upward, so the strip appears on the ceiling. A solid is drawn where the pointer is, so it gets no strip; ideas 2 and 3 cover it.

- **Touch**: this carries most of the load, because the strip is normally well below the finger. With no finger down it rests under the last pour point, so the phone always shows a loaded state.
- **Mouse**: live on hover.
- **Keys**: arrows move the pour point, Space pours, and the strip follows.

**What a stranger gets wrong**: with water they may expect it to stay on the strip, and it runs off. That does no harm. If the pour point is inside a heap there is no distance to fall, so the strip collapses onto the brush itself and reads as a plain mark.

**Cost**: about 40 lines. At most width × height grid reads: around 20,000 for a 48-column brush on a 420-row grid, and it can run every third frame. Colours are written into the image buffer after the simulation step, never into the cells.

## 2. The nozzle is towed behind the finger (A, touch)

**Hand and eye**
1. Finger down. The pour point appears 56 px above it, joined by a one-pixel line, and pours at once.
2. Drag right. The nozzle does not stay above: it is pulled along on its 56 px line like a toy on a string, so it swings round until it trails behind the finger.
3. Small finger movements inside the string's length barely move the nozzle, so slow, careful lines come out smooth.
4. The nozzle is drawn as a flat bar as wide as the brush, made of still grains of the loaded material with a light and a dark edge cell. These are the next grains to leave.
5. Lift: the line goes, and the bar stays where it was.

A fixed offset can never reach the bottom of the world. A towed one can: drag down, then sideways, and the nozzle comes down to the finger's level. Near the top edge it starts below the finger instead.

- **Touch**: as above. Solids use the same nozzle, and the wood appears at the bar, in clear view.
- **Mouse and pen**: string length zero, because the pointer hides nothing. Holding Shift with a mouse gives the string, for steady lines.
- **Keys**: no string; arrows move the bar directly.

**What a stranger gets wrong**: they aim the first touch at the exact spot and matter lands above it. For loose matter it then falls past the finger onto that spot, so it still looks right. For solids the first line starts 56 px high, and they correct on the second. A tap that does not move, using a solid, the spark or erase, should therefore act at the finger itself, with the string only paying out once the finger has moved 10 px.

**Cost**: about 30 lines. One distance check per pointer event: if the finger is further away than the string, move the nozzle along the line until it is not. Strokes must be interpolated between nozzle positions, not finger positions.

## 3. The grains that will be affected change first (A)

Pouring adds matter. The other actions alter matter already there, so their cursor should be that matter, changed.

**Hand and eye**
1. **Erase** loaded: cells inside the brush are drawn as a sparse 1-in-4 dither over the background. You see the hole before you make it.
2. **Push** loaded: cells inside the brush are drawn two cells ahead of where they are, in the direction the pointer is moving. The heap appears to lean.
3. **Spark** loaded: flammable cells inside the brush, and those connected to them for the next 30 cells or so, flicker between their own colour and pale yellow. Over stone nothing flickers, which says a spark there does nothing.
4. **Let fall** loaded: the whole connected solid under the pointer is drawn one cell lower than it is.
5. Press: the shown state becomes the real one.

Over empty space there is nothing to change, so only the brush's four corner cells show, light and dark.

- **Touch**: with no hover, the preview runs for the first 80 ms of the touch, then the action commits. On an 80 ms delay the action still feels immediate, and a second finger landing in that time cancels it.
- **Mouse and pen**: runs on hover. Pens that report hover get it too.
- **Keys**: runs at the pour point.

**What a stranger gets wrong**: they may think the dither is real erasing and move away to test it. The matter comes back whole, which answers the question.

**Cost**: about 90 lines, all in the draw step. Erase and push are one test per cell in the brush box. The spark's connected cells need a flood fill capped at 600 cells, redone only when the pointer changes cell or every tenth frame.

---

## 4. Pull a material up out of the shelf to set its width (B)

**Hand and eye**
1. Thumb presses Water on the shelf at the bottom. Water is loaded.
2. Without lifting, the thumb slides up. After 12 px, a bar of still water grains appears in the world at the pour point, at true width, with its landing strip below (idea 1).
3. The higher the thumb goes, the wider the bar, up to a quarter of the screen after 220 px of travel. Sliding back narrows it.
4. Lift: width set. The next touch in the world pours.

One movement picks the material and the width, and the eyes are on the world throughout. Growth is by ratio, `width = 3 × (max ÷ 3)^(travel ÷ 220)`, so the narrow end gets as much travel as the wide end. The pull starts from the current width, not from 3, so a small pull is a small change.

- **Touch**: a plain tap changes the material and keeps the width.
- **Mouse**: the same drag works. The wheel changes width by a ratio of 1.15 per notch.
- **Keys**: number keys load a material, `[` and `]` change width by the same ratio, held to repeat.
- **Pen**: the same drag; pen pressure changes flow, never width, so the shown width stays true.

**What a stranger gets wrong**: they try to drag the material into the world and drop it. The bar gets wider and nothing drops, but they have found the control. If the thumb goes past 260 px, treat it as that wish: start pouring at the thumb.

**Cost**: about 50 lines. Pointer capture on the shelf cell, with `touch-action: none` on the shelf. Nothing per frame beyond ideas 1 and 2.

## 5. The other thumb works the valve while the first one pours (B)

**Hand and eye**
1. One finger is down and pouring.
2. A second finger lands anywhere else. It pours nothing.
3. Sliding that finger up opens the stream and sliding it down narrows it, live. What changes is the falling water itself.
4. Lift the second finger: the width stays. Lift the first: the pour stops.

This is not a pinch. The distance between the fingers means nothing, only the second finger's own vertical travel counts, so the first finger can stay exactly still over a target. It uses the same ratio as idea 4.

- **Touch**: two thumbs with the phone held sideways, or a finger and the other hand's thumb upright.
- **Mouse**: wheel while the button is held.
- **Keys**: Up and Down while Space is held pouring; Left and Right still move.
- **Pen**: the other hand's finger on the glass is the valve.

**What a stranger gets wrong**: they put a second finger down expecting two streams, and get one stream that changes width. Others try a pinch: one finger usually moves up or down as they do it, so something sensible happens. A palm can land as a second finger, so ignore contacts within 60 px of the screen's side edges and require 10 px of travel.

**Cost**: about 35 lines: a map of pointer ids, with the first as the nozzle and the second as the valve. No per-frame cost. It needs two hands, so it is an extra to idea 4, never the only way.

## 6. The width catches on gaps already in the world (B)

**Hand and eye**
1. The width is changing by any route: pull, valve, wheel or keys.
2. The page knows the clear space around the fall below the pour point: the hopper's mouth, the space between two walls, the top of a bucket.
3. When the width reaches the narrowest of those, less one cell on each side, it holds there for the next 14 px of thumb travel. The two walls' edge cells light up for as long as it holds.
4. Keep going and it lets go and carries on growing.

The useful width is usually "just fits in there", and a thumb cannot hit that by eye. The world supplies the stops, so no numbers or presets are needed.

- **Touch**: as above. On Android a 10 ms vibration can mark the catch. iPhone Safari does not offer vibration to web pages, so the lit walls must be enough.
- **Mouse**: the wheel holds for two notches.
- **Keys**: `F` jumps straight to the fitting width.

**What a stranger gets wrong**: they may feel the control stick and push harder, which is the right response. In a cluttered scene there could be a stop every few pixels, so offer only the narrowest gap, and only when it is over 8 px wide.

**Cost**: about 45 lines. While the width is changing, walk down from the pour point and read left and right on each row until something solid. A few thousand reads, and none when the width is at rest.

---

## 7. One shelf holds everything, with no separate tool menu (C)

The visitor now has to work out tool and material and size. Most pairs make no sense: nobody pours steel or draws water in place. So remove the tool choice.

**Hand and eye**
1. One row of eight cells, 48 × 44 px, across the bottom of the phone: Sand, Water, Lava, Oil, Wood, Hand, Spark, Nothing.
2. Tapping one loads it, and its kind decides the action. Loose things pour. Solid things are drawn in place. Hand pushes. Spark lights. Nothing erases.
3. The cells show the action by how the sample sits: loose grains fall through the cell, a solid is a still block, Nothing is a cell with a hole through to the page behind. The name is written under the sample at 11 px.
4. On the top edge of the loaded cell sits a bar of that material exactly as wide as the brush, up to 97 px, lying over its neighbours. That is the size readout, at true size, and it is attached to the thing it describes.
5. Tapping the loaded cell again raises a column of its relatives above it: Water gives ice, steam, acid; Wood gives steel, jelly, glass. Tap one and it takes over that cell. The column closes on the first touch of the world.

- **Touch**: one 44 px shelf and one 44 px title strip (idea 10) take 88 px. That is about 10 percent of an 844 px screen, and about 13 percent of the shorter area Safari leaves with its bars showing.
- **Mouse**: the same shelf, with all 25 visible on a wide screen.
- **Keys**: 1 to 8 load, and the same number again steps through the relatives.

**What a stranger gets wrong**: they will not guess that a second tap opens relatives. A cell with relatives shows the top 6 px of the next sample behind it, like a stack of cards. Some will still stay with eight things, and eight is enough for a first visit.

**Cost**: about 120 lines of HTML, CSS and JavaScript. Real `<button>` elements with `aria-pressed`. Draw the samples once to small canvases; only the loaded one animates, at 10 frames a second.

## 8. Drawn solids are held by nails, and pulling a nail drops them (C)

Drawing a solid and letting it fall are two modes today. Make the difference an object in the world.

**Hand and eye**
1. Draw a stroke of wood. When the finger lifts, a nail appears at each end: a 3 × 3 cell bright head with a dark edge.
2. The plank stays up. Water and sand hit it and it holds.
3. Tap one nail: it goes, and the plank swings down from the other.
4. Tap the second: the plank falls.
5. Tap a fallen solid with the Hand loaded and a nail goes in at that point.

A solid that is fixed now looks fixed, and no "drop" tool is needed on the shelf.

- **Touch**: the nail's touch area is 44 px, but only for a tap: under 200 ms and under 8 px of movement. Any drag starting there pours or draws as normal. Loose matter begins to flow at once and stops as the nail pulls out, so a tap costs a few grains.
- **Mouse**: the nail's head brightens when the pointer is within 12 px. Click to pull.
- **Keys**: `N` steps through the nails and Enter pulls the chosen one.

**What a stranger gets wrong**: they draw a plank expecting it to fall and it hangs there. The nails are the visible reason, and a tap on the odd bright dot is the likely next move. Short strokes under 20 px get one nail, so they do not become clutter.

**Cost**: the most expensive idea here. If solids are already rigid bodies, swinging on one nail is a pin joint and the rest is about 80 lines. If they are only fixed cells, leave out the swing: pulling either nail drops the piece. That needs only a connected-cell label and the existing fall action.

---

## 9. The opening world funnels every pour into a turning wheel (D)

**Hand and eye**
1. The first paint is a picture of the scene in the page's own HTML: slopes from both sides, a large wheel in the middle, a thin stream of water already on it.
2. The same picture is the level file. Each colour stands for one material, so the script reads its pixels into cells and starts from exactly the image on screen. Nothing jumps and there is no loading state.
3. The wheel turns slowly on the thin stream. Matter leaves through the floor, so the scene can run for hours without filling.
4. Sand is already loaded, at about 60 px wide, in a strong orange against the blue water. Its landing strip rests on the left slope.
5. The visitor touches anywhere. Orange sand pours. Because the slopes span the whole width, it runs down to the wheel wherever it began, and the wheel speeds up within about two seconds.

The first touch therefore has a second result, away from the finger, that they caused. A pretty scene that ignores the visitor does not do that.

A 1 KB inline script records touches from the first paint. If someone presses before the simulation is ready, those points are replayed when it starts, so an early touch still pours.

- **Touch, mouse and keys**: the same for all. The first Space press pours at the resting point.
- **Reduced motion**: the wheel waits, and starts with the first touch.

**What a stranger gets wrong**: they may touch the wheel itself. Sand lands on it and turns it the other way, which is a good result. They may fill the scene faster than it drains, so size the floor drain for a 60 px stream.

**Cost**: one hand-made scene and a day of tuning the slopes, plus about 60 lines for reading the picture and replaying touches. Save the picture as lossless PNG at grid size, scale it with `image-rendering: pixelated`, and keep colour profiles out of the file so the colours read back exactly. A few kilobytes.

## 10. The title strip slides the world to the next scene (E)

**Hand and eye**
1. A flat 44 px strip across the top, in ordinary page text: the H1, "Falling sand game", and next to it the current scene's name and the start of the next one, cut off by the screen edge.
2. Drag the strip left. The whole world moves with it one to one, and the next scene comes in from the right as a still picture.
3. Past a third of the width, let go: it settles, the picture becomes cells as in idea 9, and it starts to run. Under a third, it springs back.
4. Going back, the last world is as you left it, from its snapshot.
5. The strip also scrolls vertically. Drag it up and the page moves under the thumb to the short description and a plain list of scenes with pictures.

Each scene is a real address, such as `/water-wheels/`, with its own title, H1, two sentences and picture in the HTML. Search engines and visitors with no JavaScript get a complete page. Someone who searched for "particle sorter" arrives in the sorter, already running.

- **Touch**: the canvas takes every touch and the strip takes none of the canvas's. That gives a phone visitor one dependable place to scroll the page from.
- **Mouse**: scene names are links, so click them. The wheel over the strip or the text scrolls the page; over the world it changes width.
- **Keys**: the links take Tab and Enter as usual. Page Down scrolls to the text.

**What a stranger gets wrong**: many will tap the cut-off name instead of dragging, and the tap must do the same slide. Some will never touch the strip, and they lose nothing.

**Cost**: about 80 lines plus the static pages. `touch-action: none` on the canvas, `touch-action: pan-y` on the strip, with the sideways drag handled in script. Moving the world is a CSS transform on the canvas and one image. The simulation is paused during the slide, so it is cheaper than a normal frame.

---

## Which to build first

**1, 2, 4, 7 and 9.** Together they cover the cursor, the finger, the size, the state and the opening, and they reuse one drawing: a bar of still grains at true width. Then 10, then 3. Ideas 5 and 6 are refinements of 4. Idea 8 is the riskiest and should wait for a check on how solids are represented.

Two clashes to settle. Idea 8's nail tap competes with pouring, so test it with lava, where a few stray grains matter. Idea 4 uses an upward drag on the shelf, so the relatives in idea 7 must stay on a second tap and never on a swipe up.

---

## What is known to go wrong

All from memory, not looked up for this answer. Check anything a decision rests on.

**Fingers and precision**
- **The finger hides the target.** Vogel and Baudisch, "Shift" (CHI 2007), describe the problem and show a copy of the covered area beside the finger. They also set out the costs of a fixed offset cursor: people can no longer aim straight at the target, and some screen edges cannot be reached. This is why idea 2 is towed.
- **Offset cursors that act on lift are more accurate but slower.** Potter, Weldon and Shneiderman (CHI 1988) compared first-contact, land-on and take-off selection. Acting on lift does not suit a pour, which has to start on contact.
- **Touch has no hover state.** Buxton, "A Three-State Model of Graphical Input" (1990). A preview that relies on hover is missing on a phone, so something must show at rest.
- **Smoothing by string works for drawing.** Lazy Nezumi Pro and the open-source `lazy-brush` library both use a pulled-string brush. They were made for steady lines, not for hiding fingers, so idea 2's use of it is untested.

**Browsers on phones**
- **The page takes the gesture halfway through.** Without `touch-action: none`, the browser decides a drag is a scroll and sends `pointercancel`, so the stroke dies. Pointer Events specification and MDN.
- **`preventDefault` can be ignored.** Chrome made touch listeners on the window, document and body passive by default from version 56. Attach to the canvas, with `{ passive: false }`.
- **iPhone Safari ignores `user-scalable=no`**, since iOS 10. Fast double taps can still zoom unless `touch-action` prevents it.
- **Edge swipes belong to the system.** A stroke starting at the left edge can go back a page on iPhone and Android. Keep controls that drag sideways away from the edges.
- **`100vh` is taller than the visible area** in mobile Safari while its bars show, so a bottom shelf gets cut off. Use `100svh` or `100dvh`, with `env(safe-area-inset-bottom)`.
- **Long presses select text or open the callout.** Set `user-select: none` and `-webkit-touch-callout: none` on the toy.
- **iPhone Safari has no vibration for web pages.** `navigator.vibrate` is missing there, so it cannot be the only signal.
- **Low Power Mode on iPhone can cut animation to 30 frames a second.** Step the simulation by elapsed time, with a cap, so it does not run at half speed.
- **Finger pressure is not usable.** Most phones report a constant value. Pressure is for pens only.

**Drawing input**
- **Fast strokes leave gaps.** Pointer events arrive less often than the finger crosses cells, so join successive points with a line. `getCoalescedEvents()` gives finer points where supported.
- **Trackpads send many tiny wheel events and mice send a few large ones.** Add up the deltas before changing the width, or a trackpad jumps from smallest to largest. In Chrome a trackpad pinch arrives as a wheel event with `ctrlKey` set.

**Accessibility**
- **Gestures need a one-finger, no-drag alternative.** WCAG 2.5.1 (pointer gestures) and 2.5.7 (dragging movements). Ideas 4, 5 and 10 are drags. Links cover 10. Width still needs a tap route on touch: tapping the size bar in idea 7 could step the width up and wrap round.
- **Target size**: WCAG 2.5.8 asks for 24 px at level AA, and 2.5.5 asks for 44 px at level AAA. Apple's guidance is 44 points.

**Falling-sand games**
- **Long element lists are the usual layout.** The Powder Toy and the older Java and Flash sand games put many abbreviated names in menus. That suits people who already play them, not a first visit.
- **Pouring into full cells usually does nothing.** Many of these games only write into empty cells, so pressing inside a heap looks broken. I know this from how such simulations are commonly written, not from a study. Move the pour point up to the first free cell when it is buried.
- **Worlds fill up.** A constant source with no drain buries the scene in a minute or two. Again from how they work. Every opening scene needs a way out for matter.

**Not known**: I have no figures on how long visitors from "falling sand game" searches stay, or which control loses them. Record time to first touch, first width change and first material change from the day it goes live.
