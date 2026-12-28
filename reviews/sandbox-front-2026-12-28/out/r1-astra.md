## Ten answers to throw away first

1. A hollow ring that follows the pointer and changes diameter.
2. A translucent disc tinted with the selected material.
3. A little tool icon attached to the system cursor.
4. A touch drawing point permanently offset above the finger.
5. A magnifying loupe above the finger.
6. Pinch with two fingers to change brush size.
7. A horizontal or vertical slider with a bigger thumb.
8. A radial menu opened by holding down on the canvas.
9. A floating toolbar of icons with a coloured selection border.
10. A random ready-made scene behind a big Play button.

## Ten things I'd prototype

My starting principle is that **the instrument should be made of the same stuff as the world**. You should be able to inspect the sand coming out of a hose before turning it on, just as you can inspect the bristles of a paintbrush.

The following are complementary in places and competing experiments in others. I'd build 1, 2, 4, 7, 8 and 9 together for the first playable version.

---

## A. The cursor

### 1. The working specimen — show one measured dose of real material

The cursor is a working sample of the selected operation, running on a very short loop.

**What happens**

1. Select sand. At the pointer, a short, level row of ochre grains appears, exactly as wide as the emitter.
2. Every 300 ms, a sample of grains travels down roughly twelve screen pixels, disappears and starts again. The number of grains represents the quantity emitted in 100 ms of actual play.
3. Widen the brush. Both the mouth and the quantity change immediately.
4. Press. The specimen disappears into the real stream. Release and it resumes.

Each operation gets its own physical demonstration.

| Operation | Specimen |
|---|---|
| Pour | Grains or droplets leaving a level mouth |
| Draw | A short, stationary piece of the actual solid |
| Drop | The same piece repeatedly falling a few pixels |
| Erase | A small checker of occupied cells being eaten away |
| Push | Three ranks of flecks travelling in the push direction |
| Spark | Individual hot pixels flashing across the ignition area |
| Blast | A burst of radial dashes reaching the actual blast radius |

The outermost occupied cells have little black-and-white registration teeth. These give the extent even where the specimen and background are identical. Keep the two inks adjacent so that at least one remains visible on any surface.

For materials whose emission rate varies independently of width, vary the specimen density independently too. Take the values from the emitter's configuration. Don't invent a pleasing visual rate.

**Inputs.** Mouse and hovering pen carry the specimen. Touch leaves it running at the last release point, initially somewhere useful in the opening scene. Arrow keys move it, Space operates it. A non-hovering pen behaves like touch.

**Likely mistake.** People will think the specimen is already entering the world. Its short repeating journey, abrupt reset and disappearance on press need testing. I would avoid fading it out.

**Build cost.** Medium, roughly two days. Generate small pixel sprites from the material palette and emitter geometry, cache eight frames per active configuration, and blit one per display frame. No second physics simulation.

---

### 2. The carbon rails — print the hidden contact on two exposed axes

When a thumb covers the working point, let the visible parts of the canvas tell you exactly where it is.

**What happens**

1. Touch the world. Material starts coming out immediately under the finger.
2. A second impression of the emitter's **horizontal cross-section** appears 65 CSS pixels above the contact. It is horizontally aligned with the actual emitter, at exactly its actual width.
3. Its vertical cross-section appears 65 pixels to the left or right, aligned with its actual height.
4. Both impressions carry the material's moving specimen. Two short registration marks on each impression identify the limits of the hidden footprint.
5. Move the thumb. The two impressions travel together. Lift it and they collapse back into the exposed working specimen.

Imagine setting something square using the scales along two edges of a drawing board. You can locate the hidden centre from the two exposed coordinates.

For a large brush the visible perimeter already does much of the work. Shorten the rails progressively as the real footprint emerges from beneath the thumb.

Choose the exposed sides at contact according to screen space. Keep those sides for the stroke where possible. Switching sides while someone is trying to line something up is disruptive.

**Inputs.** Touch gets both rails. Mouse and hovering pen get the ordinary specimen. A pen with substantial contact width can get just the upper rail. Keyboard users can hold Shift to expose the same cross-sections for alignment.

**Likely mistake.** Someone will initially expect matter to come out of the upper impression. Give the rails blunt, squared-off ends and keep their animation travelling along their own axis. The streaming animation belongs at the outlet.

The real weakness is that the player still cannot see the precise grain beneath the thumb. Idea 3 addresses that.

**Build cost.** Small, half a day to a day. Two tiny sprite strips, placement arithmetic and edge handling. No canvas readback.

---

### 3. The detachable outlet — aim with one stroke, fire with the next

Give the selected material a second use while it is already selected.

**What happens**

1. The current sand swatch contains the same working specimen as the canvas.
2. Put a finger on that swatch and drag into the world. The outlet stays parked initially.
3. As the finger moves, the outlet moves by the same displacement. Think of moving a piece of paper across a table with a hand beside it. The finger can be anywhere relative to the outlet.
4. Lift. The outlet remains there, visibly running dry.
5. Hold the selected swatch. Sand pours from that parked outlet. Release to stop.

Ordinary direct drawing remains available throughout. Touching the world always puts material there immediately.

A particularly nice consequence is that you can park a hose over a tiny funnel, then operate it from the bottom of the phone while watching the mechanism.

**Inputs.** Touch or pen drags the selected swatch to aim and holds it to feed. With a mouse, dragging from the swatch does the same thing. Arrow keys position the parked outlet and Space feeds it.

**Likely mistake.** People will expect to drag the material itself onto the canvas. Make the swatch's specimen visibly leave its socket as the drag starts. Distinguish a drag from a hold with a small movement threshold and about 150 ms of tolerance on the swatch alone.

**Build cost.** Small, about a day. One extra input state, a persistent world coordinate and pointer capture.

This is how I'd handle the fundamental contradiction in A. A touch screen cannot reveal a previously unknown contact location before contact. It can continuously show the configured instrument, and it can offer a way to position that instrument before committing.

---

## B. Changing width

### 4. The gearbox key — four strokes with four discrete effects

Give width one large rectangular key, approximately 90 × 52 px. Its face shows the current aperture as a live strip of material, the numerical width, and four small arithmetic marks around the edges.

**What happens**

1. Put a thumb anywhere in the key.
2. Flick right to double the width. Flick left to halve it.
3. Flick up to add one simulation cell. Flick down to remove one.
4. The working specimen changes at the instant the gesture crosses 12 CSS pixels. The gesture is now spent. Travelling another 100 pixels changes nothing.
5. Keep the thumb displaced for 350 ms and the operation repeats at four steps a second.
6. A plain tap exchanges the current width and the previous distinct width.

The last behaviour matters enormously. Someone building with steel and filling with water will repeatedly want a narrow pen and a fat hose.

The thumb learns four movements. The eyes stay on the world.

**Inputs.** Touch and pen use the strokes. Mouse wheel changes one step, Shift-wheel changes by a factor of two. `[` and `]` make fine changes, `{` and `}` make coarse ones. `X` exchanges widths. A pen barrel button can temporarily put the pen into the same four-stroke mode where supported.

**Likely mistake.** A diagonal stroke selects the wrong operation. Require a dominant axis before accepting it. An uncertain gesture should do nothing. Put the key in the upper row of the controls so a downward flick has somewhere to go.

**Build cost.** Small, under a day for the recogniser and repeat behaviour. Another half-day to get wheel accumulation and trackpad behaviour right.

**This is my preferred everyday size control.**

---

### 5. Cut a length — use the world itself as the measuring instrument

Let someone take the width they can see directly from the scene.

**What happens**

1. Tap the width specimen. It separates into two little end pieces.
2. Touch the left edge of a trench, pipe, ball or other feature.
3. Drag to its opposite edge. A piece of the current material is stretched between the two contact coordinates.
4. The parked specimen simultaneously adopts that width.
5. Lift. The measured width is retained and the next contact operates normally.

Use the distance between the two points, so a comfortable diagonal thumb stroke works. Round to whole simulation cells and enforce the usual limits.

This is particularly useful for making a steel plug the diameter of a wheel, or a stream wide enough to fill a channel.

**Inputs.** Touch uses the width key followed by one measuring stroke. Mouse uses a secondary-button drag. Pen uses the same key or a barrel-button drag. Keyboard users press `M`, position the two ends with arrows and confirm with Space. Wheel or brackets trim the result.

**Likely mistake.** The next intended drawing stroke becomes a measurement. The split end pieces need to be very conspicuous, and a tap without a meaningful drag should cancel the operation. Always leave measuring mode after one stroke.

**Build cost.** Small, half a day to a day. Two coordinates, a distance calculation and an overlay.

I'd test this as an alternative to the gearbox key's tap behaviour. It has a better spatial relationship to the job, but requires more attention.

---

### 6. Fit the opening — sample the empty space between solids

A width picker that understands the things being built in this particular toy.

**What happens**

1. Drag the width key out onto the canvas.
2. As the contact passes over a gap, two small black-and-white teeth catch on its solid banks.
3. The emitter changes to the width between them, less a cell of clearance on each side.
4. Move across a narrow pipe, a wide basin and another pipe. The specimen visibly snaps between their respective widths.
5. Release over the desired opening. The outlet is centred there and ready to use.

Measure across the world on several neighbouring rows. Use the median result to prevent one protruding pixel from constantly changing the answer. Ignore freely moving grains and liquid. Require two meaningful banks within the maximum brush width.

Where there is no bounded opening, keep the previous width and withdraw the teeth.

**Inputs.** Thumb or pen drags from the size control. Mouse can middle-click an opening. `F` fits the opening at the parked cursor. Wheel and bracket keys make subsequent adjustments.

**Likely mistake.** Someone will try to measure a solid object or a pool with no walls. The appearance of the two teeth is the complete account of what the instrument has found.

**Build cost.** Medium, one to two days if the simulation already exposes its material grid to JavaScript. A handful of bounded horizontal scans on pointer movement. If the world lives exclusively on the GPU, I would drop this idea rather than introduce synchronous readbacks.

This one is unusually well suited to falling sand. People spend a great deal of time making openings and then trying to put things through them.

---

## C. Knowing what is in your hand

### 7. The composing stick — assemble a visible operation from three pieces

Use a fixed, opaque workbench along the bottom. The three choices physically meet in a single working instrument.

On a 390 px phone I'd start with this exact allocation.

```text
       60      60      60      60      60       90
    ┌───────┬───────┬───────┬───────┬───────┬──────────┐
 44 │ Sand  │Gravel │ Dust  │ Salt  │ Snow  │   18 px  │
    ├───────┼───────┼───────┼───────┼───────┼──────────┤
 44 │Grains │Liquids│Solids │ Life  │Energy │  Scenes  │
    ├──────┬┴─────┬─┴────┬──┴───┬───┴──┬──┴───┬───────┤
 44 │ Pour │ Draw │ Drop │Erase │ Push │Spark │ Blast │Undo  ← see below
    └──────┴──────┴──────┴──────┴──────┴──────┴───────┘
```

The bottom row is seven 48 px tool keys and one 54 px Undo key. The material families above are illustrative.

Total height is 132 px. With a 34 px bottom safe area it occupies 166 of 844 px, leaving **80.3% for the world**.

**What happens**

1. Tap Sand. Its tile fills edge to edge with real sand texture, with the name cut into a solid contrasting nameplate.
2. The selected verb takes on the same texture **in the shape of its operation**. Pour has an open bottom with grains falling through. Draw has a solid crossbar. Drop has a detached block.
3. The width key contains a piece of the same material at the selected scale, clipped with broken ends if wider than the key.
4. That exact specimen is also working out in the canvas.

The selected material, action and size now have a family resemblance visible in peripheral vision. Unselected keys are flat ink on a single opaque surface.

Erase, Push, Spark and Blast replace the material texture on the verb and size keys with their own functional marks. The remembered material remains named, visibly at rest.

**Inputs.** Tap or click any key. Pen taps behave identically. Number keys select a material in the visible family. Letter shortcuts select verbs. All controls are real focusable buttons.

**Likely mistake.** Selecting steel while Pour is active. Give each material a remembered valid deposition verb. Steel initially chooses Draw, water chooses Pour. When the user explicitly changes steel to Drop, remember that choice for steel.

**Build cost.** Medium, two to three days. Ordinary DOM buttons, cached texture canvases and a single source of truth for the active operation. Update the controls on state changes.

---

### 8. The five specimen drawers — see the contents before opening a category

Make the category selector a miniature version of the palette immediately above it.

**What happens**

1. Each 60 px family key contains five adjacent strips of its actual materials. Liquids might show blue, amber, black, green and silver, in that order.
2. Tap Liquids. Those five strips expand into the five corresponding material keys directly above.
3. For a very short transition, the strips visibly grow sideways into their destinations. Their order stays fixed.
4. The last material used from that drawer becomes active. Its specimen starts working.
5. Tap another of the five to change material.

Someone looking for lava can find the orange-red strip before learning how you've classified lava. Someone returning to oil can learn its location.

Only the selected material gets motion. The other 24 samples are static.

**Inputs.** Thumb, mouse and pen tap the drawer, then the material. Alternatively, press a drawer and run directly onto a material above it, releasing to select in a single stroke. Keyboard uses left/right to move within a drawer and up/down to change drawers.

**Likely mistake.** Two grey materials will be hard to tell apart. Preserve the actual grain structure and give every expanded sample a permanent short name. Water and ice need distinct silhouettes as well as colours.

**Build cost.** Small, about a day on top of the workbench. Twenty-five cached miniatures and one 120 ms transition per drawer change.

I'd resist making all 25 materials equally accessible in one tap. On this screen the permanent visual inventory is more valuable.

---

## D. The opening five seconds

### 9. The unfinished machine — start with a mechanism missing its third input

Build one scene specifically for arrival. I'd start from Twin Falls.

**What happens**

- **0 seconds.** Two thin, differently coloured streams are already falling from opposite sides onto a slowly turning wheel. Below, they are making striped heaps. The simulation starts from a saved, settled state with particles already in flight.
- **1 second.** The wheel tips a small scoop of grains into the lower basin. A visible little event has happened without the visitor's help.
- **2 seconds.** Between the two streams is a gap, roughly a third of the screen wide. The working specimen is running dry there. Its sand is a third, very distinct colour.
- **First touch, whenever it comes.** A real stream starts immediately at the contact. Even a brief tap gives one satisfying measured dose.
- **After release.** The wheel or the growing heap records what the visitor did. The specimen stays where they left it.

I'd compose the scene so the upper half is mostly usable air, and put a broad catchment beneath it. Even a fairly inaccurate first touch should alter something visible.

Give the machinery a finite supply or a recirculating source. An unattended tab mustn't spend the next minute filling its own world.

**Inputs.** Touch, pen and mouse pour on contact. Space pours from the opening specimen. The first input takes a snapshot, so Undo can restore the machine.

**Likely mistake.** Visitors will assume this is a puzzle with a correct solution. Use an asymmetric, visibly playful machine with several ways for grains to spill out. Avoid sockets, scores and conspicuously exact gaps.

**Build cost.** Medium, one to three days of scene construction and testing. Save the opening state at simulation resolution, seed it deterministically, and load it through the existing snapshot mechanism. The continuing frame cost is the scene itself.

The important design work here is choosing the exact saved instant. Opening on a machine that takes four seconds to get going wastes most of the available attention.

---

## E. The page

### 10. The scene catalogue — give every machine a useful front page

Make the sandbox the first, full-viewport item in an ordinary document. The workbench is its bottom edge.

Below it is a compact catalogue.

> **Falling Sand — a physics sandbox**  
> Pour water through gravel, set oil alight or build a machine from steel and sand. Each pixel moves according to the material it is made of.

Then six scene entries. Each entry has two small, flat, pixel-perfect stills of the same machine several seconds apart.

| Scene | What the pair of stills shows |
|---|---|
| Water wheel | An empty bucket and the wheel turned under load |
| Sand mill | A full hopper and the graded piles beneath it |
| Particle sorter | Mixed grains entering and separate colours emerging |
| Lava cube | A hot centre and its changing crust |
| Twin falls | Two streams and the striped deposit they leave |
| Blob lagoon | A suspended blob and its deformed landing |

The two frames explain what is interesting about a scene at a glance. No moving thumbnails, autoplay video or explanatory overlay.

**What happens**

1. Tap Scenes on the workbench. The document scrolls to the catalogue.
2. Pick a pair of stills. Its ordinary link opens the corresponding scene at the top of the document.
3. A named scene gets its own address, heading and short description. Its initial snapshot is ready to run.
4. Undo can recover the world that was replaced during the session. Browser Back also has meaningful behaviour.

**Inputs.** The canvas owns drawing gestures. The workbench's non-drawing areas and the catalogue permit ordinary page scrolling. Mouse users get native scrolling outside the canvas. Keyboard users have a real Scenes link, scene links and a return-to-sandbox link.

**Likely mistake.** People will try to scroll by swiping the toy and pour sand instead. With a full-screen drawing surface that conflict is unavoidable. The permanent Scenes key must look like a document navigation control and remain reachable throughout.

**Build cost.** Small to medium, one to two days. Semantic HTML, static images exported from existing snapshots, real links and scene-state restoration. No continuing rendering cost below the fold.

---

## What I'd actually ship first

| Decision | First choice |
|---|---|
| Pointer feedback | Working specimen |
| Finger occlusion | Carbon rails |
| Precision placement | Detachable outlet |
| Width | Gearbox key |
| Selection | Composing stick and specimen drawers |
| Arrival | Unfinished machine |
| Page | Two-frame scene catalogue |

Keep Cut a Length and Fit the Opening as competing size-control prototypes.

I'd spend the first usability session watching **whether strangers can predict the next mark before making it**. Give them a running machine, ask them to make a thin stream of water, then a thick piece of stationary steel, then a falling piece of steel. Watch where their eyes go, how many accidental deposits they make and whether they discover how to change width without searching.

That will tell you more than asking whether they like the controls.

## What is already known to go wrong

These are findings and established observations from memory, with their provenance. The ten designs above are proposals, with no claim of experimental validation.

**Finger occlusion and targeting error are separate problems.** The finger hides the target, but people also systematically misestimate which part of their finger the device will register. The error varies with finger posture and approach angle. Simply moving every contact upwards by a constant distance leaves substantial error.

Source — Christian Holz and Patrick Baudisch, [Understanding Touch](https://www.christianholz.net/understanding_touch.html), CHI 2011.

**People need a chance to correct precise touches.** Early touchscreen experiments compared acting on initial contact, acting on release and allowing a visible cursor to be adjusted before release. The opportunity to refine the selection matters for small targets.

Source — Potter, Weldon and Shneiderman, *Improving the Accuracy of Touch Screens: An Experimental Evaluation of Three Strategies*, CHI 1988.

**Precision assistance is costly when forced on every touch.** The Shift technique used a displaced view of an occluded target and allowed the user to refine a selection. An important part of that work was adapting assistance to the difficulty of the target. Large, easy targets should remain quick to use.

Source — Vogel and Baudisch, *Shift: A Technique for Operating Pen-Based Interfaces Using Touch*, CHI 2007.

**Persistent tool modes produce predictable mistakes.** People continue acting under the assumption that a previous mode is active. Feedback tied to the action and physical maintenance of a mode can reduce those errors. Erase, Draw and Drop are particularly exposed here because the same hand movement has radically different consequences.

Source — Sellen, Kurtenbach and Buxton, *The Prevention of Mode Errors Through Sensory Feedback*, Human–Computer Interaction, 1992.

**Hover, contact and dragging are genuinely different input states.** A mouse provides sustained tracking before activation. Ordinary direct touch doesn't. An interface that depends on the tracking state loses information when transplanted to touch.

Source — Bill Buxton, *A Three-State Model of Graphical Input*, INTERACT 1990.

**Browser drawing has some very concrete failure modes.**

- A browser can take over a gesture for panning or zooming and issue `pointercancel`.
- A stroke can leave its originating element. Pointer capture keeps its events routed correctly.
- Pointer events may be coalesced. Stamping once per delivered event can leave holes in fast strokes.
- Wheel deltas arrive in different units and at different frequencies. A trackpad and a notched wheel need different accumulation behaviour.
- Device pixels, CSS pixels and simulation cells can all have different sizes. Confusing any two leads to brushes whose actual marks disagree with the cursor.

Sources — [W3C Pointer Events](https://www.w3.org/TR/pointerevents3/) and [W3C UI Events](https://www.w3.org/TR/uievents/). The rendering consequences follow from implementing canvas drawing with those APIs.

**Falling-sand controls have their own recurring problems.** My experience of toys such as The Powder Toy and other falling-sand implementations suggests four things worth testing specifically.

- A brush that emits per input event deposits different quantities at different hand speeds and on different devices.
- A brush that emits per rendered frame changes behaviour when the frame rate drops.
- A geometrically continuous stroke can still make a leaking container if the simulation's movement rules allow particles through diagonal gaps.
- A small accidental ignition or deletion can destroy work far beyond the original contact area.

These are engineering observations, not findings from a controlled usability study. The [Powder Toy controls reference](https://powdertoy.co.uk/Wiki/W/Controls.html) is a useful example of how extensive the control vocabulary of a mature sandbox becomes.

I'd therefore make emission a function of simulation time, rasterise the entire path between input samples, test walls against the actual particle movement rules, and take one undo snapshot per deliberate operation.

The cursor can then make an honest promise about what the toy will do.