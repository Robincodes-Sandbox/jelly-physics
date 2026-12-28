### Ten Obvious Answers (Excluded)

1. **Contrast ring cursor** — a double black/white circle or XOR-blended outline drawn around the pointer.
2. **Two-finger pinch to resize** — pinching on the canvas to scale brush width up and down.
3. **Side-edge vertical brush rail** — dragging a thumb up or down a strip along the left or right screen edge (Procreate-style).
4. **Long-press radial pie menu** — holding down to open a circular wheel of tools, materials, or sizes around the thumb.
5. **Floating magnifier loupe** — showing a zoomed-in circular cutout above the finger to reveal what is underneath.
6. **Discrete S / M / L / XL dot buttons** — tapping fixed preset size circles to step between brush widths.
7. **Collapsible bottom drawer / sliding swatch tray** — a scrolling shelf of materials that expands upward over the canvas.
8. **Floating translucent pill toolbar** — a rounded overlay bar hovering near the bottom edge with active borders.
9. **Animated demo scrim or ghost hand** — playing a loop behind a "Tap to play" overlay or animated pointer graphic.
10. **Below-the-fold SEO copy or hamburger menu** — hiding the heading, description, and scene list under a scroll boundary or menu icon.

---

### Ten Concrete Design Ideas

---

#### Problem A — The Cursor (3 ideas)

##### 1. True-Width Spout & Dripping Sample Grains (A)
* **What the hand does and what is seen, step by step:**
  1. As the pointer moves across the world before pressing, no circle is drawn. Instead, a crisp 3px-tall mechanical **hopper lip** (`1px` `#000` outer border, `1px` `#fff` inner core) sits at the top edge of the brush footprint, spanning the exact world brush width $W$ with two 4px downward end-ticks.
  2. Directly below the lip, the active **action** and **material** animate in pure quantized pixels at 1:1 grid scale without touching the physics buffer:
     * **Pour loose**: 3 to 18 pixel grains in the material's exact palette fall 10–16px out of the lip on a cheap modulo phase (`(frame + seed) % 14`), with grain count proportional to flow rate and $W$.
     * **Draw solid in place**: a stationary 25%-density checkerboard of the solid's exact color fills the brush footprint, locked flush inside 4 corner pixels.
     * **Drop solid**: the same solid pixel silhouette shifts down 2px and resets every 30 frames, with two 1px downward chevron pixels below it to show gravity applies.
     * **Erase**: four 4px corner brackets with a 1px black/white dashed diagonal slash through an empty interior.
     * **Push**: 3 to 7 short 6px vector ticks across width $W$, angled along the pointer's recent movement vector (pointing outward radially when still).
     * **Spark / Blast**: 4 to 8 two-pixel `#fff`/`#ff6a00` sparks alternating deterministically along the outer diameter of the ignition/blast zone.
  3. On press, the preview grains stop and real simulated pixels emerge from the exact same lip width $W$, so the transition from preview to physics is seamless.
* **Touch, mouse, and keys:**
  * *Mouse / Pen*: tracks continuously on `pointermove` at full fidelity before press.
  * *Touch*: no hover exists, so on any material, tool, or size change, the spout wakes for 1.5s at the last lift coordinate (or upper-center on arrival), then dims to a sparse 2-tick parked mark until the finger lands; on `pointerdown`, it snaps immediately to the active emission tip.
  * *Keys*: arrow keys or `WASD` can nudge a parked spout if a keyboard user is aiming before pressing `Space` to pour; changing tool/material via hotkeys refreshes the spout live in place.
* **What a stranger will get wrong:**
  * On mouse, a first-time visitor may think the animated dripping preview grains are already real sand falling into the world and wait for them to pile up before clicking. Keeping preview grain drop distance short (12px) and strictly quantized/fading cleanly out at the bottom prevents mistaking them for physics particles.
* **Cost to build in plain JavaScript:**
  * ~90 lines on a lightweight 2D overlay canvas (or drawn last on the main canvas after `putImageData`). Uses precomputed per-grain offset tables (`Int8Array`) and simple `fillRect` calls; **<0.05ms per frame**, zero allocations, zero DOM nodes.

##### 2. Hinged Periscope Stem & Parked Nozzle (A)
* **What the hand does and what is seen, step by step:**
  1. Before touch, the active brush sits quietly **parked** in the world at the last lift point (dimmed after 1.5s so it never competes with watching the simulation).
  2. When a finger touches down at `(tx, ty)`, emission does **not** happen under the pad. Instantly, a rigid 2px-wide stem (`1px` `#000` + `1px` `#fff` parallel stripes) of length **52px** extends from a small 5px contact dot at `(tx, ty)` straight up to the true emission tip `(px, py) = (tx, ty - 52)`.
  3. Material pours immediately from `(px, py)` in unobstructed daylight above the thumb, so the user sees the exact brush width, material stream, and impact pile from frame 1.
  4. As the finger pushes into the top 68px of the canvas, the 52px stem smoothly **hinges sideways** around the fingertip (computing angle $\theta = \arccos(\text{clamp}((ty - 12)/52, 0, 1))$, pivoting left if $tx > W/2$ or right if $tx \le W/2$), allowing the user to reach `y = 0` cleanly without the nozzle ever clipping offscreen or slipping under the thumb.
  5. On `pointerup`, the stem disappears immediately and the nozzle parks at `(px, py)`.
* **Touch, mouse, and keys:**
  * *Touch*: active whenever `e.pointerType === 'touch'`.
  * *Mouse / Pen*: stem length collapses to `0px` (`px = tx, py = ty`), since neither occludes the emission point.
  * *Keys*: no stem; keyboard cursor operates directly at `(px, py)`.
* **What a stranger will get wrong:**
  * On their very first deliberate aim at a small object (like trying to erase a thin wall or ignite a specific fuse), a stranger initially aims their *fingertip* rather than the periscope tip 52px above it, overshooting high on the first touch. Drawing the crisp 2px stem *on the exact `pointerdown` frame* before the second tick trains eye-to-tip lock within ~200ms, just like holding a pencil.
* **Cost to build in plain JavaScript:**
  * ~35 lines of pure trigonometry (`Math.acos`, `Math.sin`, `Math.cos`) in the pointer input handler plus two `fillRect` / `lineTo` strokes per frame on the overlay. **<0.02ms per frame**, zero offscreen buffers, zero canvas readback.

##### 3. Buffer-Sampling Polarity Caliper & True-Grid Mass Stamp (A)
* **What the hand does and what is seen, step by step:**
  1. Instead of drawing a ring or using XOR (which turns unreadable `#808080` gray over mid-tone sand, water, or steel), the cursor reads **8 perimeter pixels** directly from the simulation's existing `Uint32Array` RGBA pixel buffer at the 4 corners and 4 cardinal edges of the brush bounding box.
  2. For each of the 8 sample points, it computes integer luminance `L = (r*77 + g*150 + b*29) >> 8`. If `L > 128`, that individual 5px corner/edge caliper tick renders pure `#000`; otherwise pure `#fff`. Thus a brush straddling bright lava on the left and dark oil on the right shows black ticks over lava and white ticks over oil — guaranteed high contrast on every pixel, never mid-gray.
  3. Inside the caliper, the exact **quantized pixel cells** that will be written on press are filled at a deterministic stipple density equal to the tool's actual per-frame spawn rate (e.g., 20% density for light pour, 60% for heavy pour, 100% dithered lattice for solid wall, 4px diagonal black/white cut bars for erase) using the material's real palette colors.
  4. Moving the pointer snaps the caliper and interior stamp directly to simulation grid coordinates, showing true jagged pixel boundaries when $W$ is small (e.g., 3px) and true mass volume when $W$ is huge (25% of screen).
* **Touch, mouse, and keys:**
  * *Mouse / Pen*: renders every `pointermove` directly over the grid cells under the nib.
  * *Touch*: renders at the periscope tip (Idea 2) while touching, and flashes for 1.2s at the last world point whenever tool, material, or size changes.
  * *Keys*: pressing any size or material key immediately re-samples the 8 buffer pixels at the current cursor coordinate and redraws the stamp.
* **What a stranger will get wrong:**
  * At very large sizes (near 25% of screen width) with dense stipple fill, the interior preview can briefly look like solid matter already placed on screen. Keeping loose-pour interior stipple capped at <=18% pixel occupancy (and using alternating scanlines for solid-draw) ensures the live world behind it remains clearly visible.
* **Cost to build in plain JavaScript:**
  * ~65 lines. Reading 8 integers from an existing `Uint32Array` backing the `ImageData` avoids `getImageData()` GPU stalls completely. Drawing the caliper ticks + quantized interior stamp directly into a tiny scratch region or overlay canvas costs **<0.04ms per frame**.

---

#### Problem B — Thumb Brush Sizing Without a Slider (3 ideas)

##### 4. Rubberband Mouth-Pull (B)
* **What the hand does and what is seen, step by step:**
  1. On the bottom bar sits a single **48×48px live-aperture button** displaying a 1:1 graphic of the current brush width.
  2. The user presses that button with their thumb and **slides outward into the canvas without lifting**. Their eyes stay on the world, never looking back at the button.
  3. Once the thumb moves >6px from the button center, a crisp 1px dotted tether links the button to the thumb, and the **true-size brush caliper blooms in clear view 64px above the thumb** (or at the last-used world spot), updating live over the simulation.
  4. Pull distance $d$ from the button maps **logarithmically** from minimum (`2px` at $d \le 12\text{px}$) to maximum (`25%` of canvas short side at $d = 200\text{px}$): $W = W_{\min} \cdot (W_{\max}/W_{\min})^{\text{clamp}((d-12)/188,\, 0,\, 1)}$. Sliding closer to the button shrinks it back smoothly; sliding farther expands it to quarter-screen width in one natural thumb arc.
  5. Lifting the thumb locks $W$, clears the tether, and immediately returns the canvas to pouring.
* **Touch, mouse, and keys:**
  * *Touch*: press-and-drag out of the 48×48px Mouth button; single tap without dragging cycles nothing (or flashes the world ghost so you can verify current size).
  * *Mouse*: scroll wheel anywhere on canvas scales logarithmically by `1.18×` per notch (`Shift` + wheel = `1px` steps); clicking and dragging out of the Mouth button works identically to touch.
  * *Pen*: dragging out of the Mouth button works identically, or holding the pen side-button while dragging away from the nib stretches the same logarithmic tether in place.
  * *Keys*: `[` and `]` (also `-` and `=`) scale by `1.22×` per tap; holding repeats smoothly at 12Hz.
* **What a stranger will get wrong:**
  * A stranger who *taps* the Mouth button expecting a popup menu or stepped change will see only the live world ghost pulse and wonder why nothing opened. Making a short tap (<6px move) smoothly nudge size up one octave (wrapping back to 4px after max) OR gently vibrating the button border gives immediate feedback while preserving the continuous pull-out gesture.
* **Cost to build in plain JavaScript:**
  * ~50 lines: `pointerdown` with `setPointerCapture(e.pointerId)` on the button, `Math.hypot` distance calculation on `pointermove`, one `Math.pow` formula, and drawing the 1px tether + world caliper. **<0.01ms per frame**, zero layout thrashing.

##### 5. Corner Knurled Jog-Dial (B)
* **What the hand does and what is seen, step by step:**
  1. Tucked in the bottom-right thumb corner is a **56×56px solid mechanical disk** (`#111` fill, 16 crisp 1px white/black radial gear ticks around its perimeter, and the live brush width numeral + scaled center dot inside).
  2. The user rests their thumb on the dial and **rolls it in a small circular motion** (clockwise to widen, counter-clockwise to narrow) — or flicks along its upper rim — while looking straight at the middle of the physics world.
  3. Because rotation is **purely relative** ($\Delta\theta$ computed via `Math.atan2` between consecutive samples around the dial center, with a fallback linear tangent delta when the thumb is within 8px of center), touching down **never causes a sudden size jump**.
  4. Every 15° of rotation scales $W$ by `1.08×` (one full 360° crank sweeps ~6.3×; ~1.6 turns covers the entire `2px` to quarter-screen range). The perimeter ticks visibly rotate on screen to match the thumb, the live true-size brush caliper scales at the last world point in real time, and where supported (`navigator.vibrate(4)` on Android), a tiny pulse fires at each doubling (`4, 8, 16, 32, 64px`).
  5. Lifting the thumb leaves $W$ locked and fades the world ghost after 200ms.
* **Touch, mouse, and keys:**
  * *Touch*: thumb-roll directly on the 56×56px corner dial (`setPointerCapture` keeps tracking even if the thumb drifts outside the 56px box during a big spin).
  * *Mouse*: scroll wheel anywhere on the canvas scales $W$ and visibly spins the corner dial's ticks in sync; dragging in a circle on the dial also works.
  * *Pen*: dragging around the dial works, or holding the pen barrel button and circling anywhere on the canvas turns the same virtual dial centered on the nib.
  * *Keys*: `[` / `]` or `,` / `.` step the dial by one 15° detent and visibly tick its rim graphics.
* **What a stranger will get wrong:**
  * Users trained on linear controls often drag straight *up* or *left* across a circular dial instead of orbiting it. Adding a hybrid delta (`delta = 0.7 * angularDelta + 0.3 * (dx - dy) * k` when drag radius is small) ensures both circular thumb-rolls and straight upward/rightward thumb flicks expand the brush predictably without fighting the user.
* **Cost to build in plain JavaScript:**
  * ~70 lines: `atan2` delta with `[-PI, PI]` wrap-around clamping, a 16-tick canvas/SVG rotation transform, and logarithmic clamping. **<0.02ms per frame**.

##### 6. In-World Span Caliper (Single-Shot Measure-to-Fit) (B)
* **What the hand does and what is seen, step by step:**
  1. Suppose a visitor sees a funnel mouth in the Particle Sorter or a bucket on the Water Wheel and wants a brush *that exact width* — or wants a huge quarter-screen blast.
  2. They tap a dedicated **44×44px Caliper tile** (`|↔|`) once. Its border inverts solid white (armed for a single gesture).
  3. Looking directly at the target gap in the world, they touch down on one edge of the gap and drag across to the opposite edge. **No material pours during this stroke.** Instead, two crisp vertical 1px caliper jaws span from the anchor point to the live thumb position, filled with the active material preview at true grid scale, clamped at `25%` of screen width (where the jaw ticks flash solid `#fff` to show the ceiling).
  4. The instant the thumb lifts, $W$ locks to the exact measured span `clamp(dist, 2, canvasW * 0.25)` (with a soft dead-zone mapping `0–12px` drag to `2–5px` so fine brushes stay immune to fingertip jitter), the Caliper tile automatically disarms, and the very next touch pours immediately at that exact size.
* **Touch, mouse, and keys:**
  * *Touch*: tap `|↔|` once, swipe across the desired span in the world, lift to lock and auto-return to pour. (If the user drags *directly off* the `|↔|` button instead of tapping first, it seamlessly measures that drag distance too.)
  * *Mouse*: **right-button drag** (or `Alt` + left-drag) anywhere on the canvas measures a span on the spot with zero toolbar clicks; scroll wheel remains available for incremental nudges.
  * *Pen*: hold the pen side-button and drag edge-to-edge across the target width on canvas; release locks size.
  * *Keys*: hold `B` and move the pointer (first position becomes left jaw, live pointer becomes right jaw; releasing `B` locks the span); `[` / `]` adjust incrementally.
* **What a stranger will get wrong:**
  * A stranger who taps `|↔|` and then forgets they armed it may make a long sweeping stroke expecting sand to pour, only to get a huge brush instead. Keeping the armed state visually unmistakable — inverting the entire cursor to crisp black/white open caliper jaws and auto-disarming after **one** stroke (or on tapping any other control) — makes recovery effortless and self-teaching on the very first try.
* **Cost to build in plain JavaScript:**
  * ~55 lines: a boolean `measuringSize` flag, recording `(startX, startY)` on `pointerdown`, computing `Math.hypot(x - startX, y - startY)` on `pointermove`, drawing two perpendicular jaw lines + center preview, and clearing `measuringSize = false` on `pointerup`. **<0.01ms per frame**.

---

#### Problem C — At-a-Glance Tool, Material, and Size on a 390×844 Phone (2 ideas)

##### 7. Flush 5-Slot Pixel Instrument Dock & Flat 5×5 Material Matrix (C)
* **What the hand does and what is seen, step by step:**
  1. Anchored flush to the bottom safe edge is a single **opaque `#0e0e0e` 48px-tall strip** with a 1px `#2e2e2e` top hairline (occupying `48 / 844 = 5.7%` of height, ~`8.1%` including iOS bottom safe inset — leaving **>91%** of the screen to the toy).
  2. Across the 390px width sit exactly **five >=44px slots** separated by 1px vertical rules, zero scrolling:
     * **Material Well (`116×48px`)**: a live 32×32px mini pixel swatch rendered in the material's actual texture/motion (e.g., falling ochre grains for Sand, blue wave dither for Water, solid grain for Wood) beside its crisp uppercase monospace name (`SAND`).
     * **Action Stamp (`84×48px`)**: a 1-bit 16×16 pixel icon + 1-word verb (`POUR`, `WALL`, `DROP`, `ERASE`, `PUSH`, `SPARK`) topped by a 3px solid accent stripe in the active material's color (white for Erase/Push, `#ff6a00` for Spark).
     * **Size Aperture (`64×48px`)**: a 1:1 true-pixel width bar/dot (switching to a `1:2` tick mark + crisp numeral above 34px), doubling as the B1 Rubberband Pull or B3 Caliper trigger.
     * **Undo Step (`62×48px`)**: 1-bit rewind arrow + up to 5 tiny 2px dots showing available world snapshots.
     * **Scene Button (`64×48px`)**: 1-bit frame icon + active scene index (`1/6`).
  3. Tapping **Material Well** snaps open (0ms transition, opaque `#0e0e0e`, 1px grid lines) a **5×5 full-width matrix (`390×240px`)** docked directly above the rail: all **25 materials** visible at once in 5 rows by physics class (*Powders, Liquids, Solids, Reactive, Elastic/Special*), each cell `78×48px` with its swatch + name. One tap selects the material, auto-couples its default action (`POUR` for loose, `WALL` for solid, while preserving `ERASE`/`PUSH`/`SPARK` only if explicitly re-tapped), and snaps the matrix shut.
  4. Tapping **Action Stamp** snaps open a single 1×6 row (`390×48px`, `65×48px` per cell) showing all 6 verbs at once; one tap selects and closes.
* **Touch, mouse, and keys:**
  * *Touch*: every target in both the docked strip and the 5×5 / 1×6 grids is `>= 62×48px`. Touching anywhere on the open canvas while a grid is open immediately closes the grid and begins pouring.
  * *Mouse*: identical clicks; hovering cells in the 5×5 matrix previews the material name/palette immediately without tooltips.
  * *Keys*: `M` toggles the 5×5 material matrix; `1`–`6` select the 6 actions directly (`Pour, Wall, Drop, Erase, Push, Spark`); `Z` / `Ctrl+Z` triggers Undo.
* **What a stranger will get wrong:**
  * A user who switches from `SAND` to `STEEL` while wanting to drop falling steel blocks (rather than draw a fixed wall) may expect `STEEL` to fall immediately until they notice the Action Stamp switched to `WALL`. Flashing the Action Stamp's 3px top bar once for 250ms when auto-switching between `POUR` and `WALL` draws the eye straight to the adjacent verb slot so `DROP` is one tap away.
* **Cost to build in plain JavaScript:**
  * ~160 lines of plain DOM (`div`/`button` flex/grid) + a tiny 2D mini-canvas (`32×32px`) updated at 10Hz for the active Material Well. **0.00ms per frame** during canvas drawing (zero DOM mutations while pouring).

##### 8. Corner Instrument Cartouche with In-Place Swipe-Flip (C)
* **What the hand does and what is seen, step by step:**
  1. No full-width bottom bar exists. The physics simulation runs **all the way to the bottom screen bezel**, so sand and water visibly pile up on the floor across the middle of the viewport.
  2. Only two crisp, opaque `#0d0d0d` 1px-bordered rectangular **corner cartouches** sit on the bottom safe margin:
     * **Bottom-Left Cartouche (`176×48px`)**: left half (`104×48px`) shows the live material color block + name (`SAND`); right half (`72×48px`) shows the active verb + 1-bit icon (`POUR`).
     * **Bottom-Right Cartouche (`104×48px`)**: left side (`48×48px`) is the single-tap **Undo Snapshot** button; right side (`56×48px`) is the **live brush size gauge** (which also acts as the B2 Jog-Dial or B1 Mouth-Pull).
  3. Total chrome footprint on a 390×844 phone is `280 × 48 = 13,440 px²` (**4.1%** of the screen; **<5%** even with a top-right scene button — leaving **95%** of the screen to the toy, with a 110px open floor gap in the bottom center).
  4. **In-place Swipe-Flip**: besides tapping either half of the Bottom-Left Cartouche to pop its compact opaque grid, **swiping left or right directly across the Material tile** flips immediately through the 6 core materials (`Sand ↔ Water ↔ Lava ↔ Wood ↔ Oil ↔ Jelly`) with a crisp 1px edge tick — and **swiping across the Action tile** flips directly through `POUR ↔ WALL ↔ DROP ↔ ERASE ↔ PUSH ↔ SPARK`, updating the world cursor preview instantaneously without ever opening a menu.
* **Touch, mouse, and keys:**
  * *Touch*: thumb reaches both bottom corners comfortably; horizontal swipe >18px on either tile steps ±1 through the cycle; tap opens the full 25-material or 6-action selector.
  * *Mouse*: scrolling the mouse wheel while hovered directly over the Material or Action cartouche cycles materials/actions in place; clicking opens the full grid.
  * *Keys*: `Q` / `E` flip materials, `Tab` or `1`–`6` flip actions, `Ctrl+Z` triggers Undo.
* **What a stranger will get wrong:**
  * First-time visitors won't discover horizontal swipe-flip on the cartouche immediately, and may only tap — which still works 100% cleanly via the full picker. Worse, sand can pile behind the opaque corner boxes where the user forgets it exists; beveling or keeping the simulation floor active across the full width while letting `ERASE` reach up to the cartouche edge prevents trapped pools.
* **Cost to build in plain JavaScript:**
  * ~110 lines: two absolutely positioned flex containers (`pointer-events: auto`) over the canvas plus a 25-line horizontal-delta swipe detector (`Math.abs(dx) > 18`). **0.00ms per frame** during play.

---

#### Problem D — The First Five Seconds (1 idea)

##### 9. Mid-Cycle Water Wheel Cold-Open with First-Touch Sand Pour (D)
* **What the hand does and what is seen, step by step:**
  1. At `t = 0.0s`, the page renders straight into the live **Water Wheel** scene — no modal, no splash card, no scrim, no text prompt. Before the first painted frame, the engine runs 90 headless simulation ticks (or loads a compact RLE state snapshot) so a gentle built-in spout in the upper-left is **already pouring blue water** onto a slowly turning pixel wheel above a shallow basin, leaving the upper-right 60% of the canvas calm and dark.
  2. World snapshot `#0` is automatically committed on load so the visitor can undo back to this exact clean state at any time.
  3. The visitor's active tool is pre-loaded with **`POUR` + `SAND`** at **`18px`** width — bright warm ochre (`#e8c170`) for immediate figure-ground pop against dark space and blue water, directly fulfilling the "falling sand game" search expectation.
  4. At `t = 0.3s`, the quiet parked spout (Idea 1) appears in open air above the wheel's right side, shedding 4 phantom ochre preview grains (non-physical) to signal readiness without a single word of instruction.
  5. The visitor's **very first touch or click anywhere on the canvas** commits snapshot `#1` on `pointerdown` and pours real golden sand within `<16ms`. Grains bounce off the wheel blades, accelerate the wheel's spin, and splash into the water basin — delivering immediate, unmistakable cause-and-effect in under one second.
* **Touch, mouse, and keys:**
  * *Touch*: first finger-down immediately sprouts the periscope stem (Idea 2) and pours 18px sand; no "tap once to wake" or audio-unlock gate blocks the stroke.
  * *Mouse / Pen*: moving onto the canvas immediately replaces the parked spout with the live pointer cursor; first click-drag pours sand.
  * *Keys*: pressing `Space` pours sand at the parked spout coordinate immediately.
* **What a stranger will get wrong:**
  * A few visitors think the built-in scene water spout *is* their cursor and try to drag it, or feel hesitant to draw over a pre-built machine for fear of breaking it. Making the user's first touch pour a vividly contrasting material (`SAND` vs `WATER`) right where they touch — and ensuring the `Undo` button visibly lights up its first stack dot the instant they release — proves both ownership and safety immediately.
* **Cost to build in plain JavaScript:**
  * ~45 lines: decode a ~3–8KB RLE/gzipped initial scene array into the simulation buffer at boot, run 1 snapshot push, and start `requestAnimationFrame` immediately. **0ms extra per frame** (uses the exact existing simulation loop).

---

#### Problem E — Quiet Layer of Page for Search Visitors (1 idea)

##### 10. Semantic Hairline Masthead with 1-Tap Scene Stepper & Inline Scene Strip (E)
* **What the hand does and what is seen, step by step:**
  1. The page uses a `100dvh` vertical flex column (`overflow: hidden`) — never scrolling below the fold, never layering text over the canvas. At the very top sits an **opaque `#0d0d0d` 44px semantic header** (`1px` `#262626` bottom border) above the canvas (`flex: 1`).
  2. Inside this 44px strip live real crawlable HTML elements:
     * `<h1 class="site-title">Falling Sand</h1>` (13px crisp monospace, tappable).
     * On desktop (`>= 860px`): a short plain `<p>` (`25-material pixel physics sandbox.`) sits beside the `<h1>`, and all 6 ready-made scenes sit right-aligned as direct `<a href="?scene=...">` links (`Water Wheels · Sand Mill · Sorter · Lava Cube · Twin Falls · Lagoon`) — zero clicks to see every scene, 1 click to jump.
     * On a 390×844 phone: right beside `<h1>` sit two `44px`-tall controls — the active scene selector `<button>` (`Water Wheels v`) and a `44×44px` **Next Scene (`>`)** stepper button so a phone visitor can flip through all 6 toy machines with one tap.
     * Directly under the 44px header on phone arrival only sits a **22px single-line `<p>`** (`25-material pixel physics sandbox — 6 live scenes.`). Total initial top height is `66px` (`7.8%` of 844px; combined with a `48px` bottom bar, **>84%** of the phone remains live toy). The instant the user starts their **first canvas stroke**, that 22px `<p>` collapses (`max-height: 0; overflow: hidden`) — staying intact in the DOM for crawlers and screen readers, and re-expanding if the user taps `<h1>`.
  3. Tapping `Water Wheels v` on mobile snaps open an opaque `390×156px` **2×3 scene grid** directly beneath the top bar containing real `<a href="?scene=...">` links for all 6 scenes (`Water Wheels`, `Sand Mill`, `Particle Sorter`, `Lava Cube`, `Twin Falls`, `Blob Lagoon`), each with a crisp `36×24px` `image-rendering: pixelated` static preview bitmap + scene title + 1-line description below. Clicking any scene loads it immediately via `history.replaceState` (no full page reload) and closes the grid.
* **Touch, mouse, and keys:**
  * *Touch*: `44px`-tall scene picker and `44×44px` `>` stepper; each tile in the 2×3 scene grid is `195×48px`. Tapping the canvas closes the grid and resumes pouring.
  * *Mouse*: on desktop all 6 scene links are single-click directly in the 40px top bar without opening anything.
  * *Keys*: `N` / `P` cycle next/previous scene; `Shift+R` resets the current scene cleanly.
* **What a stranger will get wrong:**
  * On mobile, some visitors tap the `>` next-scene stepper accidentally and panic thinking their creation is gone forever. Pushing the current canvas state onto the Undo snapshot stack *before* loading the new scene means a single tap of `Undo` restores their previous world intact.
* **Cost to build in plain JavaScript:**
  * ~80 lines of HTML/CSS + URL `?scene=` query parsing (`URLSearchParams`) + 6 tiny embedded base64 PNG/canvas pixel thumbnails (<1KB each). **0.00ms per frame** during simulation.

---

### Facts: What Is Known to Go Wrong With Touch Drawing and Sandbox Controls

1. **Fingertip occlusion and systematic touch-landing bias**
   * A fingertip hides ~10–14mm (~40–55 CSS px) of the display directly over the target, and users systematically register contact slightly below and to the side of their perceived aiming point because the visual center of the finger pad sits above the capacitive centroid.
   * *Source*: **Holz & Baudisch (CHI 2010, CHI 2011)**, *"The Generalized Perceived Input Point Model"* and *"Understanding Touch"* (Microsoft Research / Hasso Plattner Institute); **Vogel & Baudisch (CHI 2007)**, *"Shift"*.

2. **Mobile browser gesture hijacking breaks canvas drawing**
   * Without explicit lockouts (`touch-action: none`, `overscroll-behavior: none`, `-webkit-user-select: none`, `-webkit-touch-callout: none`, and non-passive pointer/touch handling), downward strokes trigger pull-to-refresh, holding still to pour triggers iOS text-selection loupes, rapid taps trigger double-tap zoom, and horizontal strokes starting within ~16–24px of the left/right screen edge trigger iOS Safari's OS-level back/forward navigation (which JavaScript cannot reliably cancel once started at the extreme bezel).
   * *Source*: **W3C Pointer Events & CSS `touch-action` / `overscroll-behavior` specifications**, **Chrome Developers documentation** (passive default listeners introduced in Chrome 56), and **WebKit / iOS Safari gesture handling behavior**.

3. **Fast strokes leave leaking gaps unless interpolated and coalesced**
   * At 60Hz rendering, a quick finger flick crosses 40–100px between frames. Stamping only at raw `pointermove` coordinates turns solid walls into dotted lines that leak water and sand. High-polling mice and 120Hz displays also coalesce intermediate points between frames.
   * *Source*: **W3C Pointer Events Level 3 (`PointerEvent.getCoalescedEvents()`)** and standard raster/falling-sand engine practice (Bresenham / swept-capsule interpolation between `(prevX, prevY)` and `(x, y)`, as used in *The Powder Toy* and *Sandspiel*).

4. **Finger pressure and contact radius cannot be trusted for brush sizing**
   * Mapping `PointerEvent.pressure` or `width`/`height` (`Touch.radiusX`/`radiusY`) to brush width fails across most phones: browsers without hardware pressure support report a constant `0.5` or `1.0` for active touch, and digitizer contact radii vary wildly or report fixed quantized steps across Android OEMs.
   * *Source*: **W3C Pointer Events specification** (mandating `0.5` fallback for non-pressure hardware) and **MDN Web Docs (`PointerEvent.pressure`, `Touch.force`)**.

5. **Multi-touch pointer collisions slash accidental streaks across the world**
   * If a second finger or resting palm touches the canvas while drawing and the engine tracks only global `(lastX, lastY)` instead of locking to a single primary `pointerId` via `setPointerCapture()`, the line interpolator connects finger #1 to finger #2 — slicing an unintended wall or erase trench right across the user's scene. Mixing `touch*` and `mouse*` listeners also causes delayed (~300ms) synthetic "ghost clicks" that drop unwanted blobs after lift.
   * *Source*: **W3C Pointer Events (`pointerId`, `isPrimary`, `setPointerCapture`)** and **MDN Touch/Pointer Events migration documentation**.

6. **Dynamic mobile viewport shifts cause pointer-to-canvas coordinate drift**
   * On mobile Safari and Chrome, the collapsible address bar changes viewport height; using `100vh` instead of `100dvh` or caching `getBoundingClientRect()` offsets causes the pour point to drift 40–80px vertically from the finger after any chrome resize or orientation shift. Similarly, placing controls flush against the bottom 20px on modern iPhones collides with the OS Home Indicator swipe bar unless `env(safe-area-inset-bottom)` is honored.
   * *Source*: **CSS Values and Units Level 4 (`dvh`/`svh`)**, **WebKit engineering blog (New Viewport Units)**, and **Apple Human Interface Guidelines** (44×44pt minimum targets + safe-area insets) / **Google Material Design** (48×48dp touch targets) / **Steven Hoober's thumb-zone studies** (*Designing Mobile Interfaces*).

7. **Per-frame `getImageData()` stalls mobile frame rates**
   * Calling `ctx.getImageData()` every frame on an accelerated 2D or WebGL canvas to inspect underlying pixels (for cursor contrast or material eyedroppers) forces a synchronous CPU–GPU readback flush that drops mobile frame rates sharply. Contrast checks and lookups must read from the simulation's own CPU-side typed array (`Uint32Array` / `Uint8Array`).
   * *Source*: **MDN Canvas Optimization documentation** (`getImageData` readback cost and `willReadFrequently`) and browser graphics pipeline architecture (Skia/Blink & WebKit GPU-backed canvas readback warnings).

8. **Physics propagation breaks stroke-level undo unless snapshots are captured on `pointerdown`**
   * Unlike a static paint app, a single misplaced pixel of lava, acid, or spark keeps mutating thousands of neighboring pixels even after the user lifts their finger. Undo cannot simply erase the last brush stroke — it must restore a full compressed world snapshot captured on `pointerdown` *before* the stroke injects matter, and opening on a blank screen leaves new visitors unsure which material pairs react.
   * *Source*: Design conventions and postmortems of browser falling-sand sandboxes — notably **Max Bittker's *Sandspiel***, **Dan-Ball's *Powder Game***, and ***The Powder Toy*** snapshot/stamp undo architecture.
