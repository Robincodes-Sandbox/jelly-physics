## A. Kill these eight

| # | Why it fails | What the stranger does instead |
|---|---|---|
| **1** | A stationary touch cursor that sheds real-looking grains looks like a leak. | Taps somewhere else to stop it, depositing more material. |
| **3** | Dragging a swatch into the world already has an obvious meaning to a novice. | Drags it where they want sand, releases, sees nothing pouring and abandons the gesture. |
| **4** | The key conceals six commands behind one appearance. | Taps it repeatedly, alternating between two widths, and concludes those are the available sizes. |
| **7** | Two fingers spreading on a phone means zoom. | Tries to inspect something closely, stops the stream and accidentally selects an enormous brush. |
| **8** | It changes the meaning of the next stroke without a visible change to the world. | Taps width, draws their intended wall, and wonders where the wall went. |
| **10** | Strips of unfamiliar pixel materials give no useful indication of which drawer contains what. | Opens drawers sequentially looking for water. You've built a search task into the first ten seconds. |
| **11** | The height budget is already blown on a 640 px viewport. With the heading, controls consume 27.5%. | Tries to draw near the bottom of the world and hits an action key. |
| **13** | The missing stream is only obvious to somebody who knows what the completed machine looks like. | Pours sand directly onto the most interesting moving part, jams it and never discovers the intended interaction. |

## B. Keep these seven, with surgery

| # | Most likely failure | Smallest prevention |
|---|---|---|
| **2** | The echo looks like a second emitter. | Make it a hollow pair of end brackets connected to the contact point by fine lines. Show the width without duplicating the matter. Flip below near the top edge. |
| **5** | A true-size brush preview looks like another material swatch. | Give the key a permanent thin-to-thick wedge behind the specimen. The control must advertise variation even at rest. |
| **6** | A slightly diagonal attempt to scroll the shelf changes width. | Lock the gesture to its first decisive axis. Require 12 px of predominantly upward movement before changing width. |
| **9** | A full row of complete keys looks like the entire inventory. | Always expose part of the next key. Put Sand, Water, Stone and Fire within the initial visible run. |
| **12** | Existing motion swallows the visual evidence of the visitor's first touch. | Confine the moving machinery to the bottom quarter. Leave a large, quiet, contrasting sky. |
| **14** | Undo restores an empty world because simulation ticks have displaced the pre-clear state. | Retain a GPU-side snapshot immediately before Clear. Only another deliberate edit can advance that undo history. |
| **15** | The heading spends scarce vertical space on information the search result already supplied. | Move it below the toy whenever the combined chrome exceeds 20% of the visible viewport. Keep Scenes accessible in the remaining controls. |

The shelf in **9** needs a hard layout constraint. On a 360 px phone, five 44 px action keys and a 90 px width key leave **50 px for materials**. That arrangement is dead. Give materials their own horizontal row and put actions and width on a second row.

## C. Width

**Primary: 5. Also ship: 6, provided it earns its place. Kill 4 and 7.**

Five is the only candidate where the most primitive exploratory action, tapping the thing that resembles a brush, can produce an immediately intelligible change.

I'd give it four well-separated tap sizes. Dragging supplies continuous adjustment. The drag must let you shrink from the starting width without first growing it. Use signed displacement along a visible thin-to-thick diagonal, with logarithmic scaling.

Six earns consideration because it combines two decisions people frequently make together. It must never be necessary to discover it.

### The test

Recruit 250 first-time visitors on their own phones. Randomly assign 50 each to **4, 5, 6, 7, or 5+6**. Identical worlds, materials and starting widths. No demonstrations.

Give them three tasks in sequence.

1. “Make a pile of sand.”
2. “Make a much wider stream of water beside it.”
3. “Now make a very thin stream of water.”

Measure from the appearance of each instruction.

- **Primary metric:** percentage producing water at least twice the initial width within ten seconds of task two.
- Percentage subsequently producing water at half the initial width within five seconds.
- Median time to first intentional width change.
- Accidental deposits, aborted pours and unwanted width changes while browsing.
- Whether the first touch produced visible feedback within 100 ms, measured separately from simulation input latency.

Instrument pointer events, selected material, brush width and frame presentation. No world readback required. Screen-record a subset to distinguish intentional discoveries from accidents.

I'd require **80% unaided success** on task two. Ship 6 alongside 5 only if the combination improves completion by at least ten percentage points without materially increasing accidental width changes. Expand the sample if the result is close.

## D. Five replacements

### 1. The displaced world

**Hand:** Press anywhere.

**Seen:** A circular shader distortion pushes the pixels hidden beneath the fingertip outward into a narrow visible annulus. The actual simulation continues at the original coordinates. The user can see the sand emerging and colliding around their thumb.

**Wrong guess:** They think their finger physically repels matter. Particularly dangerous when Push exists.

### 2. The working width gauge

**Hand:** Touch anywhere along a horizontal control containing a continuous staircase of increasingly wide openings.

**Seen:** A tiny stream falls through the selected opening inside the control. Sliding sideways moves between openings. The stream changes width immediately. Every 44 px section offers a useful size.

**Wrong guess:** They expect the little stream to fall into the main world. Keep the sample visibly contained.

### 3. Reaction specimens

**Hand:** Select Water, then browse the material shelf.

**Seen:** Each visible material key contains a miniature isolated sample encountering water. Fire goes out. Sand settles. Oil floats. Selecting another material changes the experiments.

**Wrong guess:** They assume tapping a key mixes the two materials immediately. The selected material needs a strong, persistent outline.

### 4. The disposable floor

**Hand:** Pull down a 44 px handle integrated into the bottom boundary of the world.

**Seen:** A progressively wider section of floor opens. The creation drains out under gravity. Release closes it. A full pull empties the world.

**Wrong guess:** They expect to reveal more controls or scroll the page. The floor must visibly separate on the first few pixels of movement.

### 5. Carbon paper

**Hand:** Draw a shape, change material, then tap a small key displaying the silhouette of the last stroke.

**Seen:** The previous stroke repeats in the new material at the same coordinates. A stone channel can be filled with water. A trail of fuel can be ignited along its length. Store pointer samples and replay them through the existing deposition path.

**Wrong guess:** They expect the silhouette to be Undo. Show the new material travelling along the miniature stroke before they tap.

## E. The most likely fatal failure

**The stranger never realises width is something they can change.**

They'll discover pouring by touching the world. They'll discover materials because several visibly different substances sit beside one another. A single width key has neither advantage. It shows the current state while concealing the existence of alternatives.

Worse, the visitor can have a reasonably entertaining thirty seconds without discovering it. Your engagement figures could look healthy while the central interaction fails.

The first prototype I'd build is **9 with the working width gauge from D2**, an empty upper world and sand already selected. Put it in front of ten strangers. Watch their second and third actions. That's where the design lives or dies.