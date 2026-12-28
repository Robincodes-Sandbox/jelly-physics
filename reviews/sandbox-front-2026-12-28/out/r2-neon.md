### A. Killed (10 of 15)

**1. Working specimen**
- **Why it fails:** Phones have no hover, so parking an animated cluster of falling-and-resetting grains where the finger last lifted looks like stuck, glitching sand floating in midair.
- **What they do instead:** They think the physics broke and tap or scrub the floating grains to clear them, pouring more sand and dragging the "bug" across the screen.

**2. Echo above the finger**
- **Why it fails:** A second true-width emitter floating 65 px above the fingertip looks like an offset nozzle or a dual brush, not a status mirror for what is under the thumb.
- **What they do instead:** They aim with the visible upper copy, sliding their finger 65 px too low and dumping matter in the wrong place until they assume touch calibration is broken.

**3. Detachable outlet**
- **Why it fails:** Swatches have universal tap-to-select affordance; nothing indicates a material button can be dragged onto the canvas and held as a remote valve.
- **What they do instead:** They tap swatches and never discover outlets—or accidentally drag one while scrolling the shelf, parking a mystery emitter on the canvas while failing to switch materials.

**4. Gearbox key**
- **Why it fails:** A five-way directional flick grammar on one unlabeled 90×52 px button is invisible, and tapping only toggles between two widths.
- **What they do instead:** They tap it repeatedly expecting a size cycle or menu, watch it ping-pong between two widths (or do nothing on first tap if no prior width exists), assume sizing is broken, and stop trying.

**6. Pull from the shelf**
- **Why it fails:** Dragging upward from a bottom horizontal shelf directly collides with horizontal scrolling, sloppy thumb taps, and OS bottom-edge home swipes.
- **What they do instead:** They tap normally and never discover width—or drift 15 px upward during a rushed tap and silently shrink their brush to a tiny sliver every time they pick a material.

**8. Cut a length**
- **Why it fails:** Tapping the width key silently puts the whole canvas into a hidden measuring mode with no prompt or dialog allowed.
- **What they do instead:** They tap the width key, see nothing open, drag on the canvas to pour sand, get zero sand, and accidentally set a 250 px brush that floods the world on the next touch.

**10. Five drawers by family**
- **Why it fails:** Five drawers of five keys hold 25 materials, not ~35, and tiny unlabeled pixel strips on a 44 px button are unreadable visual noise on a phone.
- **What they do instead:** Hunting for Water or Fire, they play blind whack-a-mole tapping drawers at random while the pop-up row eats into the 80% toy area.

**11. Three-row workbench (132 px)**
- **Why it fails:** 132 px plus a 44 px top strip consumes ~176 px (~27% of a typical 650 px mobile browser viewport), violating the 80% rule, squeezing 7 labeled keys onto a ~375 px width, and dumping the bottom row into the OS gesture zone.
- **What they do instead:** They mis-tap adjacent rows, trigger system back/home swipes from the bottom row, and feel boxed into a narrow strip of canvas.

**13. Opening machine with a missing third stream**
- **Why it fails:** A stranger with ten seconds of patience will not diagnose an unlabeled Rube Goldberg contraption to deduce a missing input slot.
- **What they do instead:** They poke the middle of the screen or right on top of the moving streams within one second, missing the gap or clogging the machine and ignoring the setup entirely.

**15. 44 px top strip + ordinary page below**
- **Why it fails:** Putting a scrollable web page underneath a full-screen touch-drag canvas creates a mobile scroll trap and burns a third of the 20% chrome budget on a static heading.
- **What they do instead:** Either they drag vertically near the bottom bar and accidentally yank the toy half off-screen (triggering browser address-bar resize jank on the WebGL canvas), or the locked canvas blocks scrolling so they never reach the page below.

---

### B. Kept (5 of 15) — Single Failure Mode & Smallest Fix

**5. Thumb pad**
- **Most likely to go wrong:** "True size" inside a ~44–52 px button breaks at both extremes—a 2 px brush looks like a dead speck and a 60 px brush fills the whole button like a flat color swatch—while dragging downward from a bottom corner hits OS edge gestures.
- **Smallest change:** Draw a faint max-width reference ring inside the key with a 4 px minimum visual dot (logarithmic scale), anchor the live true-size preview in open upper-center canvas while dragging, and measure drag strictly upward/inward with `touch-action: none`.

**7. Second finger as a valve**
- **Most likely to go wrong:** Palm or bezel edge touches on frameless phones register as a second finger, abruptly halting the pour and snapping brush width to the full screen span; intentional two-finger pinches are also often zoom attempts.
- **Smallest change:** Ignore secondary touches within 24 px of screen edges, drive width from *relative* spread delta after 12 px of movement (never raw finger distance), and draw the live brush diameter directly between both fingertips.

**9. Single named scrolling shelf + auto pour/draw**
- **Most likely to go wrong:** Pinning five 44 px action buttons (220 px) plus the width key (~52 px) beside the shelf leaves ~100 px on a 375 px phone—less than two visible materials—hiding the other 33 off-screen.
- **Smallest change:** Keep only Erase, Push, and Spark inline at the head of the same scrollable strip (move Undo/Clear to minimal top-corner overlay pills), front-load the 6 highest-contrast crowd-pleasers (Sand, Water, Stone, Fire, Plant, Gunpowder), and deliberately clip the edge of the next tile on the right to signal horizontal scroll.

**12. Turning water wheels on arrival, sand loaded**
- **Most likely to go wrong:** Visitors mistake a busy animated center for a looping video, or their first center-screen tap lands directly on solid wheel blades where sand cannot fall, breaking the 100 ms pour expectation.
- **Smallest change:** Keep the water wheel compact in the lower-left third so the entire center landing zone is empty dark air directly above the wheel's buckets.

**14. Instant Clear + Undo**
- **Most likely to go wrong:** A stranger mis-taps Clear, panics, taps the canvas once (overwriting a 1-slot buffer), or assumes Clear is irreversible because Undo is silent; meanwhile CPU readback for undo breaks the GPU constraint.
- **Smallest change:** Store an 8–16 frame ring buffer of GPU-resident texture snapshots (zero CPU readback), always snapshot before Clear, and morph the Clear button itself in place into a highlighted "Undo" button for 4 seconds so the mis-tapping thumb reverses it at the exact same coordinates.

---

### C. Width Control Verdict & Test

- **Primary:** **5 (Thumb pad).** It is the only option that works one-handed and succeeds on a stranger's very first exploratory tap (discrete wrap-around steps), while rewarding drag with continuous control.
- **Also exist:** **7 (Second finger as a valve)**, using relative spread delta and edge rejection. It costs zero screen area and serves two-handed users who instinctively pinch. Kill 4 and 6.
- **Measured test:** Run a 5-arm randomized split on incoming first-time mobile search traffic (`n ≥ 400` sessions per arm: `4-only`, `5-only`, `6-only`, `7-only`, and `5+7`), supplemented by 15 unmoderated mobile screen-recorded tests with the single prompt "build a thin wall, then pour a wide pile of sand." Measure client-side without GPU readback:
  1. **Intentional width-change rate within 30 s:** % of sessions changing width and pouring for ≥500 ms afterward.
  2. **Accidental-change rate:** % of width changes followed within 2 s by Undo, Clear, or an immediate reversing width change (exposes 6's scroll-drift and 7's palm/zoom misfires).
  3. **Range coverage:** % of sessions using both narrow (≤4 px) and wide (≥16 px) widths (exposes 4's two-value toggle trap).
  4. **10 s bounce and 60 s retention.**
  - **Ship rule:** Primary must hit ≥50% intentional width-change rate with <10% accidental rate; keep `7` alongside `5` only if `5+7` beats `5-only` on intentional changes or 60 s retention without raising accidental changes by >2 percentage points.

---

### D. Five Non-Obvious Replacements

**1. GPU finger-offset loupe (fine brushes only)**
- **Hand:** Holds and drags slowly with a brush ≤6 px.
- **Seen:** A 3× circular GPU-magnified lens sampling the *real* simulation texture directly beneath the thumb (zero CPU readback), with a hairline spawn crosshair, floats 70 px above the fingertip and disappears on lift or fast movement.
- **What a stranger gets wrong:** They try to poke inside the floating lens with their other hand or expect the zoom to stay open after lifting.

**2. Second-finger tap-to-pin faucet**
- **Hand:** While pouring with finger 1, briefly taps (<180 ms, no spread) anywhere with finger 2, then lifts both.
- **Seen:** A tiny pulsing ring locks at finger 1's spot and pours continuously hands-free (e.g., feeding a wheel while drawing stone below); tapping or erasing the ring shuts it off.
- **What a stranger gets wrong:** One-handed users never discover it, and two-handed users doing a sloppy pinch accidentally spawn a runaway fountain they don't know how to delete except via Clear.

**3. Live-physics micro-simulation swatches**
- **Hand:** Scrolls one flat bottom ribbon and taps any material tile.
- **Seen:** Each 44×48 px swatch runs a tiny 4-frame GPU micro-loop of its actual behavior—sand trickles, water ripples, stone sits jagged, fire licks upward—making pour-vs-solid self-evident without labels explaining physics.
- **What a stranger gets wrong:** They assume the moving tile is a live dispenser button that drops a packet per tap, or get visually distracted by thirty animated thumbnails beneath the canvas.

**4. Reaction-pair companion slots**
- **Hand:** Picks any material and pours for >1 second.
- **Seen:** Two reserved slots right beside the active tile smoothly load its highest-chemistry partners (Water surfaces Plant + Lava; Gunpowder surfaces Fire + Stone; Metal surfaces Acid + Spark), exposing the 35-material depth without drawers.
- **What a stranger gets wrong:** Muscle memory breaks when slots reshuffle—they tap where Water sat two seconds ago and unexpectedly grab Lava.

**5. Hold-and-scrub GPU snapshot Undo**
- **Hand:** Taps Undo to step back once, or presses and drags horizontally on Undo.
- **Seen:** The live world scrubs smoothly backward and forward through the VRAM texture ring buffer—collapsing dams rebuild and explosions un-explode—resuming live simulation on release.
- **What a stranger gets wrong:** They expect stroke-only undo and are startled when the whole running world (including the water wheel) jumps backward in time, or scrub past the moment they wanted.

---

### E. Most Likely Reason the Whole Design Fails

**Invisible gesture cleverness colliding with a 10-second mobile budget.** The designer treated "no tooltips, tours, hints, or dialogs" as license to hide core controls behind an undocumented grammar of flicks, upward pulls, modal length cuts, detachable drags, floating echoes, and spatial riddles—while ignoring real phone geometry (375×650 viewports, OS edge gestures, and WebGL cold-start shader compilation eating the 100 ms first-pour window). A stranger arriving from Google touches once, hits either a stuttered startup or a dead/surprising control response when trying to change material or width, assumes the site is janky, and hits the browser Back button at second 6 without ever discovering 33 of the 35 materials.
