
## 2026-10-05, first live window (`jp live`, commit 3599374)

- "when I click to add particles they're like 100px wide bars that drop down though. overall super slow."
  Measured: at 0.1 m pixels the tank is 38 m tall, so it reads as slow motion; at a human-scale 6 mm pixel the
  solve needs 13 substeps a frame at cfl 1 (about 17 fps). The solve is 427 small dispatches a substep; particles
  are under 5% of the time.
- "app keeps jumping up in front of windows, please stop it stealing context!" Never open windows on Robin's
  screen for checks; checks run headless.
- "it just doesn't look like realistic fluid at all. start again."
- "I'm not even sure what you're building here, it's deviating massively from original idea. fluid should act as
  fluid sure but should be pixel based still." And: "rocks, wood etc they tumble and fall as objects, but can
  splinter, break, in doing so they return to pixel/particle form." "think in terms of material properties too."
  "they flow and move very realistically, but can run simulation using larger pixels for speed."
  Lesson: the GPU tank chased particle counts and a smooth-surface render; the game is visible pixels whose
  behaviour comes from material properties, with objects that break back into pixels. Big pixels are allowed.

## 2026-10-05, APIC vs FLIP film at a 1.5 cm pixel (e0bb56c)

- "oh shit yeah that's looking better! Yeah the bottom one looks good." The FLIP transfer (ADR 0014) with lone
  drops drawn as pixels, at a 1.5 cm pixel, is the accepted water look. Build on it.
- "make sure you're taking notes and committing as you go please." Every verified step gets a commit, a line in
  STATE.md, and a note here or in the ADR before moving on.

## 2026-10-05, sandbox with bodies (0975f3e)

- "Nice. starts getting ludicrously slow after just a bit of water, sand, gravel etc". The body tools land; the
  matter step at the 1.5 cm play pixel is the cost. Measure per material before changing anything.

## 2026-10-05, sandbox after the button styles (cbdae0a)

"It looks like the interface is maybe 2x too big (it's way off bottom of screen)." Fixed in df25ab5: the scale fits
height as well as width. "The whole sand pile, all particles are still jittering. Are we still calculating a lot for
particles that could be assumed to be mostly at rest? Can some particles be allocated more compute time than
others?" Measured: a settled 1.5 cm heap creeps at 0.008 m/s mean (0.5 px/s), 0.019 max, 12 s in, still 13 substeps
a tick. Answer: settle and mobilise (brief 4.4), chunk activity (4.3), substeps per region (ADR 0008).

## Priority (2026-10-05)

"priority is speed then appearance then physical accuracy". Cases carry a kind in that order (ADR 0018). A slightly
creeping heap frozen still and cheap beats one that is accurate and jittering; the accuracy bands stay and show WRONG.

## Settling (2026-10-06)

Asked why sand slows everything: the substep is global and the grains' elastic wave sets it. "ok yeah go for it, set
up tests, figure out what's the best way to model all this, ensure it's a principle that will apply to plenty of other
materials". The answer is ADR 0019: one rule for every material, the solver decides what moves.

## Speed (2026-10-06)

Voice note 09:02: "I want to try and get a 5 times optimization boost ... I want to see this, but running 5 times
faster". Priority "speed then appearance then physical accuracy". Approved grains without the elastic wave, then
threads: "ensure whatever solutions you add in apply across the board to all simulations". Saw the filmstrip
(report/grains, frictional rounder and smoother, 6.2x on his floor): "ok great yeah that sounds good". ADR 0020.

## Tools and materials on the GPU (2026-10-07)

Robin, on the GPU picture matching the CPU's: "ludicrously good ... matches the original CPU version, much faster".
Next: "implement the 10 we had in cpu mode". For stone, a click drops a pebble, holding grows it to a stone, a rock, a
boulder, up to a sensible limit, "interesting eventually seeing how that works with e.g. cohesive materials, how rocks
embed". Objects stay distinct from particles. A draw mode where things "stick in place, even e.g. ice, lava ... let it
drip/flow, but not drop as particles". Probably no dropping metals. "how best to build this UI as a very expressive
interface". He's still deciding ("I don't know"). The proposal is ADR 0034.

## GPU first (2026-10-07)

Robin asked whether the sand pour really ran on WebGPU. It ran on the CPU: the dropdown kept saying webgpu, and the
status line gave the reason. "as we keep adding features to the GPU version, it's going to be harder to keep the CPU
branch aligned ... we just focus purely on a GPU solution". He wants detection of systems that cannot run the toy, and
the CPU fallback kept. He asked whether integrated graphics would cope. ADR 0035.
Then: "fine we gate it behind a gpu cap. Others can still play with the CPU sandbox which I assume we can
relatively easily backport some things to". Asked whether the 746 dispatches a substep can come down: roadmap only,
in STATE.
Then: "let's not sacrifice anything in the GPU path just because we might be backporting it later".

## Drop and draw (2026-10-07)

"on the left have a materials button and a draw button. each opens up a new list of materials. draw has e.g. its own
brush size, shape ... it is a draw pen, but once drawn, that material acts like that material". Then: "if we want
structures, you have to build an actual structure! e.g. build a rock pillar, put a platform on it". The platform
dips under a poured stream, and its support tilts unless it is bedded in sand: "COMPLEX I guess but start planning
all that out please, how can our gpu solver help". ADR 0034 reshape, ADR 0036.

**2026-10-09, the hinterland look.** "Nice. This is something! ... needs a lot more work in terms of alignment and how
it works visually." The frame for the 3D look is a fish tank seen from halfway up: above the water the tops of the
waves, below it the other layers as material seen through the water; opaque matter in front (gravel, soil) still hides
what is behind it, with the mound showing over it. ADR 0050 "Looking 3D", the fish tank.

**2026-10-09, after the fish tank.** "this is a little more along the right lines, still a huge amount of graphical
issues to fix". Dictated: gravel dropped should pile up at the front with its depth travelling backwards; he wants to
drop at the front, middle or back and see piles there, the surface interpolated between the layers; water settles
level, lava, tar and gravel stay undulating. The six points (waterline alignment, no opaque streaks under the water,
a smooth lit seabed with its section, lighting and shadow for the eye height, a glass or meniscus band at the front,
spray in depth): "all those six points, yes, good ... work on all that in the order that you think is best". ADR 0050
"The landscape between the flats".

- 2026-10-09, on the hinterland viewer at 414f828 (per-material slopes, viscous liquids kept to their flat): "This is clearly getting somewhere. Still a long way to go, but getting somewhere!"
- 2026-10-09: "hold back on agents now please (let them finish) just run everything yourself now" -- after seven agents in a morning; let running ones finish, start none.
- 2026-10-09: "is the prompt in my clipboard, ensure that you always do that and say so after saying safe to clear" -- then "add that to skill": the user-scope `milestone` skill (`~/.claude/skills/milestone/`) puts a resume prompt on the clipboard at every milestone and says so after the safe-to-clear line.
- 2026-11-03, on the works film: "lots of e.g. little black specks in say sand etc where I assume it's gaps between things, I want material to look much more contiguous." ADR 0073: enclosed gaps take the grain's colour or the liquid's body; a bed went from about 30 % background to under 2 %.
- Robin, 2026-11-03 (#90): "careful about pressure, because pressure seems to make things crash". Never stop matter
  against an invisible boundary (a lid, a clamp row) where it can stack. A band ceiling as a lid lost 13-22% on
  re-entry; a far ceiling with free flight kept it all. Prefer room over walls.
- Lava quench (Robin, 2026-11-04): lava "looks great, it starts looking crunchy as it's cooling down" (the vapour quench
  plus ADR 0045's viscosity ramp, perf-stability). Keep that look when lava sets to basalt (#119).
- Water and lava mixed (Robin, 2026-11-04, voice note 115350): water caught in or under cooled lava "should still look
  solid"; boiling water drawn with bubbles between lava grains reads as holes in the rock (#121).
- Steam at one matter cell (Robin, 2026-11-04, voice note 122834, #125): "a bit too long lasting and fast ... should
  be a bit more graceful", "way too dense and thick", "expands too much", and hollow: "you see the outline of the steam,
  but what's like these hollow bits?". Finer air meant less numerical mixing, so hot plume cores stayed too hot to fog.
- Lava with water trapped inside going unstable (same note): "That looks good." Keep it while fixing the runaway (#126).

- 2026-11-04, foam on new-materials: "foam just looks a bit like snow, need to work on that will be interesting new
  behaviour". A cohesive granular reads as snow; foam wants its own behaviour (spray, drainage, collapse), not
  snow's parameters. Also: three new liquids didn't draw at all, because GPU material ids were 5 bits and the cases
  only read positions. A material isn't verified until a recorded check sees it drawn.

- 2026-11-04, guns: aim like the hose (arrow direction, not velocity); check units on everything, shots included; the
  tracer should be a subtle fading zip with sparks, the muzzle flash stronger; impact debris is a few real particles
  thrown off the surface, not a spray. *"craters need to be formed from actual, you know, the forces, don't do fake
  craters"*: the round's momentum and energy go into the matter as forces and the solve makes the crater; a scaling law
  is a check, never the carve.
  The same in every liquid, lava included: *"it should slow the bullet down a suitable amount based on the actual
  properties of the material and also see a suitable splash at the surface ... pushing some material backwards along
  the path"*. Drag from the liquid's density and viscosity, and a splash made by the solve.
- 2026-11-04, fire: *"we should assume oxygen is available in a 3D space ... even tho we simulate in a 2D plane we sort
  of assume this is happening in a sort of 3D world ... the amount of oxygen available for flames should be much less
  bounded. Only in cases where e.g. a fire is happening in an enclosed space or underground"*. The slice is a cut
  through a 3D world: open air feeds through its faces, enclosed spaces don't (#154). A wide tar fire burned low.
  Then: *"this might make sense for steam or smoke to behave as if it's in a 3D space, otherwise e.g. steam collecting
  in a 2D plane as before becomes too dense too quickly"*. Heat, smoke and steam use the same openness (F1); "so any gas basically": one rule for every gas.
  And the limit: *"for sim purposes it's 2D ... ability to pipe hydrogen into a space but it's sort of in a 3D space for
  some purposes but for e.g. pressure, container, it's 2D"*. 2D decides flow, pressure and containment; only air the 2D
  geometry leaves unconfined exchanges through the faces. A box or bucket is walled in depth too.
  *"a fire burns it like it's a 3D e.g. sphere but for sim purposes it's a 2D circle"*: the slice is the middle cut
  through a 3D shape; a fire of width D is checked against a round pool of diameter D (Heskestad), not a line fire.
  Then the model: *"for oxygen maybe assume it's in a 3D space that's e.g. bounded front and back the same height as
  the area roughly"*. The world is a 3D box as deep as it is tall; a 2D air cell is a column of that depth, so oxygen
  and released gas are per column, and containment stays 2D.

- 2026-11-04: *"this might also make sense for some other reactions that otherwise happen too fast if it's a pure 2D sim. like e.g. are we fudging say lava numbers in a way that might work if we allow it to spread heat in 3D but with realistic numbers?"* then *"only if that makes sense"*. Answer: lava's row is handbook values, nothing fudged. Its crust is too slow, not too fast, and the cause is the 1.5 cm cell, not 2D (#155, skin node). The depth model does make sense wherever a compact source feeds a wide air column: gas amounts, air heating, soot radiation's optical thickness, and the dependence of pool burning rate on diameter (Babrauskas). Briefed to the fire worker. The softened Young's moduli are a timestep limit, and depth doesn't change them.

- 2026-11-04: *"yeah pool burning would look much better that way e.g. at the moment fire just spreads at constant rate in a straight line across any surface (doesn't look realistic)"*. Pool burning rate should depend on diameter, and spread should come out of the physics: slow and pulsating over a liquid below its flash point, fast above it, accelerating upward and with the wind, slow downward, and a ragged front.

- 2026-11-04: *"it'd be good to try and do some aliasing or anti-aliasing across the board because everything does look a little bit jaggy ... make things look kind of smoother without losing the accuracy of the pixels"*. ADR 0079's corner rule isn't enough. Smooth along the real slope, and where the particles say where the edge is, draw it there.

- 2026-11-04 (voice 182907, branch viewer stability): stability "looking better", sand slipping on a slope is "probably fine". Liquid in sand should soak into the pores and get trapped, oil as pockets, not rise through the heap and churn it (#160). Lava dropped into water or under sand makes the mass slump, then churn with pockets opening and sinking back, ending in a 62 m/s runaway pause (#161, #126).
- 2026-11-04 (typed): liquid and sand should share a pixel, like sand in a jar of marbles: pore water, "waterlogged" sand or mud as a state, tied to water content (#153). Not total disappearance: on a beach some water stays on top, some sinks in. Wet sand darker and slightly glistening. Today "water is like a lubricant and nothing can take up its space". The next big step (#160).
- 2026-11-04 (typed): wetness as choices when adding sand (dry, slightly wet, wet, waterlogged), and "if at all possible" a water content slider for the material you're adding (#160). Add flour, the dry half of a cornflour-and-water mix (#163).

## 2026-11-04, voice note 191115: guns into snow

- Guns "looking better". Snow should compact: a pixel isn't full, so the bottom of a pile squashes denser, toward ice under enough pressure. One pistol round wobbling a whole metres-wide pile like jelly is wrong; it should shoot straight in, deep, and compress the 20-30 cm around it slightly.
- Think about the round's force in 3D, not spread over the 2D slice: it makes too big a dent.
- A puff of snow should fly out. His idea: when a round enters light material, an exaggerated outward blast from just under the surface.

## 2026-11-04: decisions on the pockets diagnosis

- #161: prove the cause with a residual readback, then treat lava crust past a set point as solid (ties to #155). No loop-ceiling change.
- #160: stage 0 (Darcy-speed slip through grains) now as the stopgap, the full pore-water stages after the merges.
- Mud, soil and sand share one wetness (saturation) field.
- Fix ledger mode on viscous liquids before instability hunt H1.

## 2026-11-04: impacts in 3D, and a realistic puff

- Firing, tracer and the outline look right. Rounds blast a bit too far through concrete; applying the force in 3D should mitigate it. Each impact should puff out smoke, dust and debris, done realistically.
- Then: "I wanted this to look pretty cool": lots of fragments, shrapnel and bits of dust flying out whenever you shoot walls and objects; into lava, little blasts of lava thrown out randomly. This replaces the earlier "a few" debris target (4-12) on #144.
- Snow from the hose should already be compacting as it leaves the nozzle under pressure. A wetness slider for snow too, not up to waterlogged, but fine powder snow should act very differently from slush.
- And wetness changes how snow compacts, and the debris it kicks out when shot or blasted.
- Snow fired out shouldn't make an even mound: with its water content it layers, falls and folds. Consider the material's structure: bands of snow, how it slides off a car windscreen in chunks, how shovelled snow piles differently.
- "At the moment essentially snow looks like foam."
- Gravel could have wetness too, and a chip size and chip variance: a mix of very small and large pebbles, just large, just small, or in between.
- Round three: guns looking better. Shots off concrete walls rebound way too much. Debris looks good but too calculated: sample the pixels thrown out by the blast and interpolate from them for more debris, of various sizes, speeds and directions; organic and messy; dust that hangs, small parts that drift, larger parts that fall back.
- Honey doesn't seem sticky enough, "honey is waaaay sticky"; looks a bit too liquidy. Asked whether it behaves sticky like real sticky things and what its real properties are. Add treacle too.
- Packed snow on water should break up with the water's motion; the same for water frozen into ice.
- 4 Nov, guns merged: guns look great. Projectiles move too fast; check the scale; slow them about 4x; the rocket 3x smaller with the explosion the same size (#178).
- 5 Nov: gravel from the hose is one stream that looks liquid; at force it should scatter pebbles and throw dust; dirt shouldn't land and flow like a perfect liquid (#179).
- 5 Nov voice note: lava under a sand pile seeps through like water; water runs through dry sand and out a small hole in seconds, never wetting it; sand acts 100% dry (#182).
- 5 Nov voice note: soil flows out a small hole and peels off a wall like dry grains; it should be damp, clump and layer (#183).
- 5 Nov, round six on master (514a907): "yeah that's looking improved". Impact smoke in the air grid, debris by impulse over mass (0.1% ejecta share kept), shared bubble trails (#175, #176).
- 5 Nov: rockets and grenades are mechanical objects, the same framework as machines: embed, displace, heat; where a charge sits sets the blast; a grenade's trail should be light (#184, #185, #114).
- 5 Nov: the RPG (call it that) is a real force-propelled round: booster ejects it, sustainer thrust, fins, drag, 2D instabilities, light guidance; real forces, fitted to the sandbox with time not fake forces (pixel-game-4#186).
- 5 Nov: explosions (grenades) drop performance a lot; optimise heavily (#89, Sol job 4).
- 5 Nov: cheats welcome where they get away with it; e.g. a blast as a growing invisible solid that shoves matter out like a dropped blob, then vanishes (engine-design 9.4, Sol job 4 step 0).
- 5 Nov: the cheat blast must respect layers: soil over rock loses the soil, keeps the rock; grow it per direction by each material's resistance.

- 5 Nov, objects and the direction: Codex takes objects in the world (grenade and RPG as real bodies with shape and rolling, an RPG on real forces with fins and light guidance, fuze types, mounts, a drive mode, a tank with tracks, a lava sprayer, pixel damage to parts); Claude agents take shading, spray, cohesion and Darcy. The direction: Scorched Earth (MS-DOS, 1991; Robin confirmed), the artillery-game genre, with much more dynamic ground. Our own design, not a recreation. On the fuze: the real PG-7V goes off at the surface (shaped charge); a delay fuze is the labelled choice for "goes slightly under before it explodes".
- 5 Nov: damage to objects is approximate, in steps: a component's lost share slows it to 75, 50, 25, 0%; no per-pixel axles or load paths (Sol brief 1g, #192).
- 5 Nov: "water mixing" means water into sand and soil (pore water, #160 stages 1-2), not liquids with each other; oil and water as they are now look realistic to Robin, leave them.

- 5 Nov 2026, voice note 2026-11-05-220020: liquids in grains need one consistent, extensible model (water in mud, oil in mud, oil in sand, water on oily sand, mercury), not a hand-written behaviour per pair. A few numbers per liquid and per grain, the pair's behaviour derived from them (#193).

- 6 Nov 2026, voice note 2026-11-06-103613 and the message after it: one physical system for everything that moves. Machines, vehicles, weapons, projectiles and debris all meet every material by the same laws: a grenade in water pays drag and floats or sinks, things stick in honey or in tar on a wall and bounce off a bare one, heat and friction act both ways. No per-weapon special cases (#208, #207).

- 6 Nov 2026, voice note 2026-11-06-113334 and the messages after it: the world is drawn and collides in 2D, but forces and amounts are reckoned as if it had a rough 3D extension. A 2D pour or splash must not throw water as a slab infinitely deep would; energy spreads out of the plane. Rule: intensive quantities (temperature, pressure, density, speed) need no correction; extensive ones from a local source (energy, momentum, heat, gas) take the slice's share of a 3D body as deep as it is wide, capped at the world's depth, and disturbances above rest lose to out-of-plane spreading. Mass stays exact, energy never rises (#215).

- 6 Nov 2026: "no arbitrary slowness, everything should work on actual force numbers - real speeds". Every projectile and physical object runs on the world tick at its real speed; the per-gun `slow` clock (#178, 4 Nov) goes, bullets included. Supersedes the 4 Nov "slow down 4x". If something reads too fast, the answer is real inputs (a throw's force, a charge), not a clock of its own.

- 6 Nov 2026, on world scale (#218): materials may look and behave visibly differently at different scales; that is the point. "We're creating materials to build worlds at different scales. An ocean of honey makes no sense. A field of lava 500m across, it's absolutely fine that it doesn't set the crust on fire." So no forcing a material to look the same at every scale: each scale gets the physics true at that size, and the palette at a scale offers what makes sense there. The weapons deployed change with the scale too, and that is a storytelling thread (Robin, same day).

- 6 Nov 2026, on world scale (#218): at large scales water soaking into sand can be disregarded, and 30 m of sand must not slide about easily when water lands on it. A 200 m body of water still digs a massive crater, but the ground reacts as ground that size does: "a 10cm wide stream of water on sand looks different to a 100m wide stream of water onto ground". Wetting, capillary cohesion and similar sub-pixel effects fade out with pixel size; impact and erosion stay, from real speeds and masses.

- 6 Nov 2026, looking at /b/spray/: "I don't see significant change at the spray endpoint ... gravel still looks like liquid". Measured counts are not the test; what reads on screen is. Gravel at 1.5 cm is about half a pixel per stone, so it must behave as discrete stones (bouncing, scattering, rolling down a heap), not as a continuum splash. Grain size against pixel size decides which (#179, #218).

- 6 Nov 2026: fine detail (spray, dust, gravel bounce, wetting polish) is drawn to a close; next is vehicles and sculpting the landscape into game scenarios, working at 15 cm per pixel (x10). The world should pan and zoom at a fixed sim scale, about 8 screens across, with full simulation where it matters and lighter simulation elsewhere if needed.

- 6 Nov 2026, on #215: "I dont mean we model the water in 3D at all just the energy we see in 2D is mitigated by some of it being lost to this 3D world. Flatworld, in a sense!" No third dimension in the sim or the draw; the 2D motion simply loses a share of its energy and momentum to an implied depth.

- 6 Nov 2026, on #230 (ice towers wobble like jelly): "want to start trying to get a sense of scale and solidity in all this. if e.g. using it as a game base, don't want the world wobbling. so even a dampening fudge factor here would work well as weight increases". Solidity beats fidelity for the softened elastic modes: damping that grows with the load above is welcome, flow and falls must stay as they are.

- 6 Nov 2026: "you can invent micromissiles for 1.5cm scale". A weapon of our own whose whole flight reads in the 6 m box at 1.5 cm, the RPG kept for the 15 cm world. Invent the weapon, not the physics: motor, airframe, drag and charge numbers all from real hardware that size (model-rocket motor certification data), the blast through blast.rs.

- 6 Nov 2026, on the micromissiles: "they should be like super nippy and also kinda unstable. think like Doom Eternal's micromissiles, really satisfying". The game is a reference for feel only, none of its names, art or look. Nippy is a small motor's peak thrust on a light airframe, at full speed within about a metre; unstable is a marginal static margin, no spin, a sourced nozzle misalignment and the air field's gusts, so the wobble and the odd tumble come out of the forces; satisfying is a fixed-cadence burst with a magazine and reload, a bright exhaust point and thin smoke, a small punchy blast.

- 6 Nov 2026, on the solid branch (#230): ice towers standing at about 85 deg after the jam law, "Ice looks GOOD!"

- 6 Nov 2026, tank on master: still sinks into sand; aiming with the cursor does not work; it seems to fire only one round (the 6 s loader reload). "This needs to use a systemwide weapons system but which can be tailored to e.g. fire from each tank independently, not just a fudge that sort of overlays on the tank."
- 6 Nov 2026: remove cursor aiming entirely. Weapons always fire from a host in the world, a vehicle or a gun placed on a turret. Firing and aiming must be independent per host, because there will be lots of independent systems, enemies and so on (#243).

- 6 Nov: shape tools (circle, square, polygon, SVG) with compactness chosen within what the material allows, optionally as a centre-to-edge gradient; shapes drop as soon as drawn, or optionally hang until damaged, when loose parts and particles fall (#245). This reverses the 3 Nov "drawn shapes stay in place; remove drop (it explodes)" (#52) for shapes: dropping is wanted, the explosion was the problem.
- 6 Nov: shapes also take a temperature, again with a core and an outer value (#245, building on spawntemp #198).
- 6 Nov: the 3 Nov drop explosion (#52) was solid bodies (a drawn block of wood), not drawn material; it doesn't bear on shape drop for grains (#245).
- 6 Nov, on mounts (#243): main-gun reload 3 s ("fine for sim"); move the tankfield turret to flat ground and fix turrets to the ground; port the nine old gun checks; merge approved. Rockets are far too big at x10 and the RPG should be shoulder-fired size: launcher and rpg rounds keep their real size at every world scale (unscaled, like the coax). Micromissiles wanted as a mount weapon option (#236).
- 6 Nov: weapons shoot other vehicles too (#248).
- 6 Nov, toy scale (#251): "get rid of 1x scale, 10x scale becomes default, keep tanks etc same size but physics scale down 4x so e.g. material flows 4x faster ... I want it to feel snappier like a game rather than the physics being as realistic as possible. tanks shouldn't be actually smaller that's just how it feels. also do actually make them 20% shorter lol. and a little more toy like, or stylised". Game feel wins over realism here. Note: a 4x shorter length scale makes gravity-driven motion only 2x faster (t ~ sqrt(L/g)).
- 6 Nov: "ensure micromissiles are enabled too" (#236, in the toy-scale build).
- 6 Nov, Twin Peaks mode (#252): "change coffee to coffee (black) and oil should be burnt engine oil (check spelling in twin peaks lore) find a 4th liquid, not wood", then "actually make it steam". The lore phrase is "scorched engine oil". Supersedes "oil should just be crude".
- 6 Nov, Twin Peaks steam (#252): "steam should be the ability to pour out steam just like a liquid but gas. And thinking of Jeffries as a kettle lol". Steam pours from the pour tool as vapour, a nod to Phillip Jeffries the kettle.
- 6 Nov, Twin Peaks purple sea (#252): "ooooh purple sea" then "give me that. and it has a sort of self sustaining wave action". A simulated sea that keeps waving (wave maker), with a purple-sky backdrop.
- 6 Nov, purple sea look: "it's liminally purple and sort of darkly tinted". Dark, desaturated, barely purple; not bright violet.
- 6 Nov: "give me 5 actually steam and purple ocean (see if you can find out what its called in lore)". Twin Peaks mode has five places; the lore has no name, reviews call it "the purple sea" (The Return, Part 3).
- 6 Nov 2026, ice towers at x10: *"yeah 1x works well ... we can keep 1x scale though for testing"*. x1 stays in the viewer as a test scale (amends the toyscale request to drop it). And: *"if we have ice that's more... like slush, or something that would stack better that'd be good"*: a material that builds towers at game scale (#255).
- 7 Nov 2026, on the tank sinking through its small wheel stations: *"can you just not approximate the tank as a rectangle and do pressure calcs that way?"* The matter sees a flat footprint under each track run, not the wheels (#258).
- 7 Nov 2026: *"ensuring all ejecta from e.g. weapon hits etc are proper speed, dont ping off too fast etc also that smoke, particles, force of weapons etc all scale with e.g. 1x 10x etc. also jelly and slime"* (#263, #264). *"allow tanks, weapons etc to fire streams of material as well as blobs of it"* (#265); *"allow setting strength and trajectory then fire"* (#266). Zoom levels 4x, 10x, 25x in place of 100x (#267), and simulation detail that follows the zoom over one equivalent world, tapering off rather than a hard line (#268).
- 7 Nov 2026, on bearing (#240) after eleven passes: *"rethink bearing too obvs trying many things but no solid results yet"*. Stop iterating schedule tweaks; step back and pick an approach that can actually land.
- 7 Nov 2026, on settling and steady state: *"simulated material that's also designed to settle more quickly ... 3s of high simulation then switch to a mode where it settles more rapidly, also "steady state" sims like water will lap gently, and if e.g. interacted with it does "simple sim" e.g. if we flood a tank ... water to act realistically but for general gameplay state should have the simple sim state"* (#269, #270). From the list: weapons, materials and sim correctness next; *"characters and machines super important too - try just a basic version of each"* (#271, #272); *"make each controllable by cpu, though we'll be looking at a turn based system but also allow in the engine for real time stuff too"* (#273, #274).
- 7 Nov 2026: *"wetting and grains, complete and merge anything that's in motion - more generally complete anything that's in motion too"*. A standing OK to finish and merge the in-flight branches, after the usual verification.
- 7 Nov 2026, late: *"you can assign 3 more agents to get through things, don't focus on testing, want to see more feature implementation (though still validate)"*. Up to six agents at once; weight new slots toward visible features (characters, machines, CPU control and the game loop, settle and steady state) over check runs. Validation stays: gate green and a recorded check of the feature itself, but no long re-check sweeps per merge.
- 7 Nov 2026, on #281 (at x2.5 no weapon broke a platform): *"yeah weapons should scale with the world"*. A weapon at world scale k is the x1 weapon made k times bigger, so it does the same thing in pixels: same crater, same cut, same arc. Not weaker ground, not a separate heavier charge (#264, #281).
- 8 Nov 2026, after trying characters on master: *"I like the tiny little dude. I'm not entirely sure what we're going to do with all these little characters and vehicles yet, but it's a good start."* Keep the figure's toy scale (ADR 0112). What figures and machines are *for* in the game is still open: don't build gameplay around them on assumption; propose and ask. Then: *"What else can you merge in right now?"*, so get verified branches onto master sooner.
