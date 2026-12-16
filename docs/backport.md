# Backport ledger (ADR 0035)

The game runs on the GPU path. The public CPU sandbox gets features as backports, chosen one by one. One row a
feature. "Backport" says what a port would take, and the feature's ADR has the detail in its "CPU backport"
section.

| feature | GPU | CPU | backport |
|---|---|---|---|
| Wet burial (0160) | Reserve the opaque foreground through relief | No relief | Keep covered pores behind the buried row. |
| Grounded deck (0167) | Constrain the pressure response at floor contacts | No speculative substeps | No port needed. |
| Detached water (0166) | Separate jets and isolated pores from pools | No volume pass | No port needed. |
| Foreground contacts (0165) | Close bounded cracks beside solid and projected edges | No foreground pass | No port needed. |
| Moving water (0164) | Limit unsupported liquid rows beside the sprite | No foreground pass | No port needed. |
| Supported stride (0163) | Two successive tread samples for loose ground | Shared runner | No port needed. |
| Loose footing (0159) | Limit supported stride and distinguish real ledges | Shared runner | No port needed. |
| Dig to rock (0161) | Use matching banks and a packed roof at a static floor | No relief | Keep open shafts clear. |
| Air gaps at vessels (0162) | Both outside contacts within reach for all materials | No relief | Keep hollow interiors separate from the outer clearance. |
| Sand wake (0158) | Both tapered banks must reach an open cut | No relief | Limit lift to the lower supported peak. |
| Picture inspector (0157) | Final draw only, off by default | No inspector | Use the unscaled image and solid and foreground masks to classify the same neighbours. |
| Dry transit (0156) | Intermittent contact in fast lateral streams | Reference unchanged | Carry the release state through deflections and scale both yield terms before the sweeps. |
| Player passage (0155) | Connected half-depth with boot contacts | Shared footing only | Match the probe height, half-cell capacity and placement in the shared section. |
| Wet chamber motion (0152) | Pressure and translating mass share a slice fraction | No chamber | Match fraction and integrate external work separately. |
| Material shoulders (0151) | One-plane spans across registered objects | No optical section | Keep dry IDs, carrier pairs and pre-composite colour. Clear air on reset. |
| Chamber boundary (0148, replaces 0147) | Prescribed face motion and mesh load receivers | No chamber coupling | Apply boundary flux from the mesh, integrate loads once and allow free tangential flow. |
| Fixed pressure faces (0145) | Incoming liquid respects closed half cells | Existing pixel sweep | Apply the fixed mask threshold on cell entry only |
| Workshop controls (0144) | Dry jump and steering | Shared jp-play movement | Feed edge and hold separately and preserve the swept mask contacts |
| Workshop patrols and immersion (0143) | Robot masks, 120 kPa Hose, support displacement, pivot pressure and wet decks | Shared robot motion and pins | Feed the robot grid query and contact impulses, add the optional save section, route blocked edits and project pressure about the pivot. Carry lighting through submerged rims. |
| Workshop footing (0142) | Boot support, slope replay and Hose pressure | Shared ground and obstruction rules | Supply the same patch samples to the player and route unobstructed pressure through the CPU hose. |
| Workshop motion (0141) | Local bed cover, diffuse paths, wave decay, chamber drag and player tools | Shared runner rules only | Feed play-scale banks and supported contacts to the runner, route the hose through the CPU tap, retain optical paths per pixel and pressure loads per face. |
| Pour depth and coverage (0140) | Supported pointer inflow, per-material outflow, silhouette and bank corrections | Fallback unchanged | Route new pointer particles at admission, carry contact through compaction, count depth exits and shade each visible row from its outside banks. |
| Partial depth (0139) | Pressure passages, bank shading and hand cover | Depth masks shared, fallback unchanged | Sample the same mask in the CPU grid and particle sweep. Keep full footprints for editing. Read grain banks after wet tint. |
| Flatland depth (0138) | Local wave loss, footing reactions and foreground liquid | Shared sole rule, reference solver unchanged | Port the supported bearing test and pressure history, then composite after lighting |
| Player sprite (0134) | Six opaque masks, ground and liquid response, injury and arcade effects | Shared jp-play motion | Supply cell, pressure and heat sampling and the colour mask |
| Workshop (0135) | Pin, pivot, motor, hammer, catapult and WKS1 saves | Shared rigid drive and fracture | Stamp fixed mounts as ground, connect controls, arm damage and saves |
| Material lighting (0136) | RGB bounce, softer sun and attenuated light from flames, sparks, lava and filled chambers | Unlit oracle | Gather emission and tile opacity in the picture pass, then apply the same bounded rays |
| vented rings and chamber loads (ADR 0133, #369–#373) | pressure regions, submerged fire, terrain-safe ejection, sealed shading | compliant contacts shared | classify narrow outlets on edit, pass side velocities, check solvent and ejection paths |
| overlapping sandbox walls (ADR 0132, #366, #367) | vented displacement routes and support for loaded gelatin sides | contact refinement shared | move live and queued matter through the new wall footprint before replacing terrain, then use the previous membrane load during projection |
| crowded matter (ADR 0131, #362, #363) | live travel limits, pressure coupling, active friction rows | rigid sweep shared | keep the CPU reference cadence and port the pressure guards if the live path is backported |
| liquid-filled gelatin membrane (ADR 0130, #354) | elastic side masks, liquid release and setup state | membrane step shared in jp-play | bind side masks and forces, swept contacts and liquid placement |
| blob material interaction (ADR 0126, #344) | finite-mass pressure coupling and thermal exchange | motion, swimming and skin state shared in jp-play | bind fluid impulses and temperature exchange to the native entity controls |
| sandbox entities and jelly blob (ADR 0125, #343) | native game step, single-flat WebGPU binding | terrain contact and behaviour in jp-play | bind terrain occupancy, the entity tick, and a pose publisher in the CPU viewer |
| growing trees and grass, root cohesion and stone pillars (ADR 0123, #339) | living masks and local apparent cohesion | growth geometry and root profile shared | wire placement, driven bodies and the root field into the CPU granular bound |
| material-mask munitions and exact edits (ADR 0096, objects checkpoint) | native flight/contact; GPU thermal exchange pending runtime verification | mask/edit/rolling laws shared; CPU matter oracle unchanged | bind calm bodies and the same typed object events; add paired environment heat exchange when CPU heat exists |
| impact dust and wall-aware puff seeding (#176) | yes | no air field | carry the same soot/heat source and cell visibility test when the CPU gets air; fragment impulse law is shared jp-play |
| shared bubble trails (#175) | jp-play state, WebGPU shell draws | game core shared; CPU viewer has no guns | bind the same native bubble snapshot; no GPU physics kernel needed |
| held ground falls when cut off (#224, BRIEF 5.8) | detach once a tick after breaks and erases (`webgpu/src/platforms.rs`) | layout laid as fills (`jp_layout`), nothing held, nothing detaches | `Sim::detach` and `Sim::hold` are shared jp-sim: call `hold` on the layout's `held` rects and `detach` on each tick's erase rects in `Sim::advance` |
| water, one density | yes (ADR 0032) | yes | (origin CPU) |
| ground drawn and erased, water placed | yes (ADR 0034 step 1) | yes | (origin CPU): the edits are `Command::Fill`/`Erase`, which the GPU takes the result of |
| brine, oil | yes (ADR 0037) | yes | (origin CPU): the GPU follows `project.rs` and `slip.rs`, held to the CPU by `tests/gpu_liquids.rs` |
| crude, lava | no (needs implicit viscosity) | yes | (origin CPU) |
| rigid bodies | no | yes | (origin CPU) |
| adapter check, one tick a frame when behind | yes (ADR 0035) | n/a | the one-tick rule is viewer code: cheap if the CPU path wants it |
| fewer dispatches a substep | roadmap (STATE) | n/a | GPU only by nature |
| drop and draw modes, held stroke, round brush | yes | yes | viewer code, shared (`tools.js`) |
| drawn solid as a stroke-shaped body | no (ground for now) | no (ground for now) | needs bodies on the GPU (ADR 0036); the CPU needs a mask body command |
| sand, gravel, soil, snow on the GPU | ADR 0038 steps 1 and 2: drawn, friction | yes | (origin CPU) |
| grain yield as the Mohr-Coulomb disc, traction-free surface, wall contacts kept | yes (ADR 0044) | no (box, rows at the surface) | small: the sweep's clamp and `corner_limit` in `granular.rs`, about 40 lines |
| the grain bound from the stress at its own point, a wall's from Coulomb on its own plane (ADR 0070) | yes | no (bounds from W) | medium: four law terms a row and the bound recomputed each sweep in `granular.rs`, the wall share in `corner_limit`, about 80 lines; after the disc row above |
| effective stress for grains in liquid | yes (ADR 0038 step 2, `friction.wgsl` `column`) | no | small: `overburden` and `limit` in `granular.rs` |
| grain slip by grain size (Ferguson and Church) | ADR 0038 | no | small: `slip.rs` `terminal` |
| bodies in the pressure solve, energy never rising | yes (ADR 0042) | no | the CPU PCG takes the same entries and two hooks (r -= K x, q += K d), the body's velocity carried through the substeps |
| drawn solids as bodies, floating and sinking | yes (ADR 0041) | bodies without matter (ADR 0017) | the coupling in `harness/src/bodies.rs` is path-agnostic; needs the CPU projection's face pressures summed per body and the push-out |
| the material contract: rows checked by family at load | shared (ADR 0043, `jp-materials`) | shared | none; the GPU state array maps to the CPU's f32 channels when a stage is ported |
| heat: enthalpy conducted on the grid, lost to the air (ADR 0045) | yes | no (enthalpy set at spawn, unread) | medium: the three kernels port as loops over particles and cells; settled pixels need the slow clock and a parity test |
| viscosity from temperature (ADR 0045, `viscosity_cold_pa_s`) | yes | no (fixed per material) | small once heat is ported: `Material::viscosity_at` is shared, the CPU's per-cell viscosity takes the mean of it |
| thick liquids (ADR 0046): viscosity after the projection, wall pull at the face, film drag | yes | no | small: reorder the CPU step, two terms in its row assembly |
| stiff liquids in the projection (ADR 0047): viscous faces weighted 1 / (rho + 4 k mu) in the pressure solve; Stokes cap on the slip | yes | yes (ADR 0081) | done: `stiffen` in project.rs |
| heat tool, temperature view, bounded hand-back (ADR 0048) | yes | no (no CPU heat) | with heat: the tool is one loop over particles, the view a tint in the CPU renderer |
| liquid among grains slips at Darcy's speed, k g rho / mu (pixel-game-4#160 stage 0, docs/adr/draft-pore-water.md) | yes | no (blob drag) | small: the least permeability per grain-majority cell in `slip.rs`, one branch in `terminal`; `permeability_m2` is already in the shared table |
| phase change, ice (ADR 0048): the shared curve, the change of form in the hand-back, the mushy conductivity | yes | no (no CPU heat) | with heat: `Material::temperature_at` is shared already; the CPU's hand-back changes `material` and `mass_kg` past the plateau and must wake a settled pixel that does |
| session recordings (ADR 0049): the view's inputs logged and replayed, prints at fixed ticks | yes | stills and note only | small: log jp_fill, jp_body, jp_grab and the pour per tick; exact, bodies included |
| the hose (ADR 0051): the pour aimed, its speed from a pressure by Bernoulli, capped by the substep rule | yes | no (the tap) | small: a velocity and an aim on `Command::Pour`, `hose_speed` moved below both paths |
| the air grid, fire, smoke and steam (ADR 0052): stable fluids on a coarse grid, integer species by donor cell, boiling at open faces, combustion, soot and fog drawn | yes | no (no CPU heat) | large: needs CPU heat first; then `air.wgsl` as a loop per kernel over a grid a quarter the size, integers exact |
| salt (ADR 0053): grains dissolving at the shrinking-grain rate into the freshest carrier, whole units, brine density, boiled dry to a grain | yes | no (no CPU heat) | small once CPU heat exists: a loop over grains after the hand-back; totals exact, particle order not |
| flame radiation from soot (ADR 0054): the air's emissivity onto open faces from its soot, and its glow out of the box | yes | no (no CPU heat) | small once CPU heat and the air exist: two local terms per cell, whole heat units |
| boiling plateau and rising vapour (ADR 0057): a second plateau on a liquid's curve; held vapour rises a cell at bubble speed | yes | no (no CPU heat) | small once CPU heat exists: one line in the curve, a stencil on the cell sums |
| flats and the 3D look (ADR 0050): a surface a flat and column, mixed in depth by world column, a column march with light, shadow and fog | yes (branch `hinterland`) | no | moderate: drawing alone over the picture; `surface`, `shape`, `field`, `relief` as loops over the CPU image, same constants |
| liquid crossing between flats (ADR 0050 stage C): a discharge per column across dz, whole particles traded, mass exact | yes (branch `hinterland`) | no | moderate: a loop over units in a fixed order, about 150 lines; donors by row make it deterministic; settled pixels wake where a trade lands |
| spray in depth (ADR 0050): back flats' drops placed at a hashed depth and splatted soft, hidden by a per-band horizon | yes (branch `spray-depth`) | no | small: a loop over picture pixels adding to two frame-sized sums, the order free since max and add commute |
| viscous crossing (ADR 0050 stage C): film drag, nu from each column's heat, a front per unit that must creep across dz before it trades | yes (branch `hinterland-viscous-cross`) | no | small with the crossing: two more column sums and two words a unit; needs CPU heat for the thinness, else nu_hot |
| grains crossing (ADR 0050 stage C): a bed per column, the avalanche q = e sqrt(g e) / 2 past dz tan(phi), whole grains traded | yes (branch `hinterland`) | no | small with the crossing: three column words, an accumulator a unit, the law in a few lines |
| sleep on the GPU (ADR 0050 stage B, built 2026-10-09): settled regions' particles frozen, their cells solid to the grid | yes | yes, by ADR 0019 | none for the law: the CPU already settles to world pixels; frozen particles are a GPU form only |
| the pressure anchor (ADR 0060): a diagonal shift per face to a solid cell (revised 2026-10-26: sleep, terrain, bodies), so a pocket sealed by sleep or a crater leaves CG solvable | yes | yes, exactly: pockets zero-meaned (ADR 0023) | none: the CPU's form is the exact one |
| the pour as a volume source (ADR 0061): matter placed into a full cell asks b1 for that outflow over the tick | yes | no (no hose; the tap packs little) | small: a per-cell count at spawn, one term in the divergence RHS |
| impacts (ADR 0064): `strike` marching rounds, breaking ground by `impact_pa`, the kick in the eraser | yes | no | small: the rule already reads the CPU sim; the kick is a velocity on the CPU erase |
| the character (ADR 0065, proposed): grid controller, active ragdoll in rapier, silhouette stamped as a body | planned | planned | small: the rig is CPU code on the CPU world; the loose query reads the CPU particles, the mask is a CPU body |
| impacts by force (ADR 0066, proposed): the march, breaking by stress and work, the impulse hand-off | planned | planned | small: jp-play is engine-free; CPU `Matter` is the test oracle |
| the enemy (ADR 0067, proposed): skin, components, behaviour | planned | planned | none: rules above the engine |
| contiguous matter: grain beds and liquid pinholes closed by enclosure (ADR 0073) | yes | yes | done with the GPU: `crates/render/src/contiguous.rs`, held to the view by `tests/gpu_picture.rs` and `gpu_ground.rs` |
| contiguous matter amended (#49): `filled` counts the liquid, nearest grain or liquid look, seam 3, `splat_near` (ADR 0073 amendment) | yes | yes | done with the GPU in the same branch: `contiguous::filled`, `contiguous::splat_near`, `lib.rs` copies the liquid pixel's colour; same tests |
| overlays (ADR 0074): `set_overlay(kind)`, temperature or pressure tinted over drawn matter, terrain and air untouched | yes | yes: `jp_overlay(h, kind)`; pressure from `Sim::pressure_at_px`, temperature ambient (no CPU heat) | small once CPU heat exists: the CPU temperature reads the particle's heat through the same ramp |
| thermal expansion (ADR 0074): a liquid's density excess follows (1 + base)(1 - beta (T - T_spawn)) - 1, past a 2e-4 step | yes | no (no CPU heat) | small with CPU heat: one line where heat hands back, the CPU projection is already variable density |
| fire and smoke pixels (ADR 0074): a ring of gas slots with set behaviour, flame flux over covered faces, pool fire burning, the fire brush | yes | no: `light` is a no-op on the CPU | moderate: a Vec of gas pixels and a loop over it, the cell count, two terms in heat; order free once spawning is per particle in index order |
| slip needs a liquid (ADR 0075): grain-only cells do not sort by density | yes: `mix.wgsl` `mixed`, grain mask in `cfg.e` | yes: `grid.rs` `mixed &= gmass < cmass` | done on both paths in the same branch; held by `granular/gravel-*-on-soil` (CPU with settling off, and `--gpu`) |
| sun lighting (ADR 0076): shadows along 45-degree rays, bounce from 8 px blocks, ambient floor 0.55, rim, shimmer in liquids | yes: `sun.wgsl`, `Live::set_lighting` | partly: `light::shade`, one optical depth for all matter, floor and rim, no bounce or shimmer | small: per-pixel kinds into the CPU picture would give it the GPU's depths; bounce is one more pass over 8 px blocks |
| edge smoothing (ADR 0079): EPX corner rule in the draw, antialiased, toggle `set_smoothing` | yes: `draw.wgsl` `smoothed` | no: the 2D canvas is scaled by the browser; toggle disabled | large for what it buys: a CPU pass over the scaled frame |
| edges along stairs and liquid contours (ADR 0091): `slopes` follows matter/air stairs and cuts along their line; `contours` draws liquid edges at the density's half-bulk crossing; `set_smoothing(true)` is `contours`, `?aa=` picks the rule | yes: `draw.wgsl` `slopes`, `contours`; `view.wgsl` edge field past `edge_at` in `dens` | no: as ADR 0079, the 2D canvas is scaled by the browser; toggle disabled | large: a CPU pass over the scaled frame, and the CPU picture keeps no density field |
| shear-rate viscosity (ADR 0077): mu_T times 1 + (r - 1) s^m / (1 + s^m) of the strain rate from this substep's scattered faces; oobleck | yes: `viscosity_mu.wgsl` (`rate_sums`), the rate rows in the second half of the viscous buffer | yes: `grid.rs`, `Material::rate_factor` of `Mac::scattered_rate` per particle for rows with the keys | done on both paths in the same branch; held by `liquids-three/oobleck-crater-*` |
| film boiling and nitrogen (ADR 0077): a film-boiling liquid's face conductivity max(k, film h / 2); nitrogen vapour in the steam slot | yes: heat rows (`heat.rs`) | no (no CPU heat): liquid nitrogen is a thin liquid at 807 kg/m3 that floats and never boils | with CPU heat: none beyond it, the film is a row value |
| the overhead band (ADR 0078): over the grid's top no grid, ballistic flight with drag, back through the edge, removed past 2 world heights | yes: `g2p.wgsl` `fly`, early returns in the per-particle kernels, `pour.wgsl` `out` | yes: `jp-matter` `band.rs`, split and merged around the substep | done on both paths in the same branch |
| carried pieces (ADR 0086): a liquid row `carries` a grain at `carries_share`; two-pixel pieces held as one by shape matching; baked beans | yes: `beans.wgsl`, `Part.b`/`Part.r`, spawned on the live pour, hose and pen | sauce only: `carries` ignored, the row is a viscous liquid | small (a piece id on the CPU particle, the spawn, four loops after the gather); not while the CPU is frozen |
| creamed corn and coffee (ADR 0099): rows only, a carrying shear-thinning cream and water at 85 C | yes | cream at its rest 110 Pa s, no kernels; coffee as water, its 85 C unread | none beyond the heat and carried-pieces rows |
| compaction (ADR 0102): a one-way compression line per grain row, each particle's volume `s^3 exp(dilation)` | yes: `p2g.wgsl` weight and deficit, `grid.wgsl` occupancy, `mix.wgsl` and `friction.wgsl` rho, `friction.wgsl compact`; dilation in `Part.r` | yes: `compact.rs`, `grid.rs classify`, `transfer.rs` | done on both paths in the same branch. CPU settling turns a compacted grain into a whole loose pixel; the extra particles a full pixel cannot take stay awake |
| the jam: slow, loaded grains held inside their yield (ADR 0103, #230) | yes | no | a per-particle velocity scale after the CPU's grid-to-particle step, W from its own column scan; the CPU is elastic-plastic, so it may not need it |

- Flour (#163): optional grain_diameter_m and particle_density_kg_m3 are shared table data. GPU g2p uses
  Ferguson/Church (ADR0038) for measured rows; CPU still uses pixel-blob slip. Backport is the same optional law
  in matter/slip.rs; pore-water density/mass remains #160 on both paths.

- Fire columns (#154, ADR0092): optional AirStats source tallies are shared, default zero. GPU pool vapour and
  associated heat scale by min(D, depth)/pixel with explicit off-slice ledgers. CPU has no air grid; oracle unchanged.

- Air cp(T) and pool feedback (#154, ADR0093): shared caloric helper/settings, beta0 default. GPU gas/heat/view
  and native readback share the integrated law; symmetric column exchange. CPU matter oracle unchanged.

- Air face transport (#154,ADR0094): same Poisson/face gradient and wall divergence on GPU; CPU has no air step.

- Cached plume geometry (#154,ADR0095): GPU-only scratch-buffer reuse at the tick boundary; CPU has no air step.

- Coupled granular pressure/friction and complete tensor warm start (#183, ADR0097): GPU solves an isotropic
  correction in the existing cell colours, uses its mean stress for yield, and retains/applies it with shear.
  CPU mechanics frozen; shared3kPa defaults apply to both. Port after the CPU's disc and local-stress laws,
  adapting its pressure/stress-row contract and warm start together.
| body friction: a body's faces in the grains' friction rows at its velocity, the impulses into its force sums (ADR 0121, #313, `matter.body_friction`) | yes: `grip.wgsl`, `friction_grip.wgsl` | no: the CPU friction has no bodies | after the CPU coupled projection (ADR 0042): tag body faces from the stamp, carry the body's velocity through the CPU rows' Gauss-Seidel, the rows' impulses into the CPU push |

- Blob contacts and personalities (#345, ADR 0127): the swept pair step and terrain law are in shared `jp-play`.
  The CPU viewer would need the entity owner and raster proxies, plus pressure and heat feedback to match wet and hot interactions.

- Moving blob wall grip (#346, #347, ADR 0128): GPU uses the existing friction and viscous body faces. CPU blob
  contact bounds are shared in `jp-play`. The CPU viewer needs its moving mask, pressure and granular traction
  coupling to run the same coating test.

- Sandbox playgrounds and props (#348–#351, ADR 0129): recipes, protected sandbox boundaries and prop lifetime
  run in the GPU viewer. Outline and momentum rules and prop data are shared in `jp-play`, with the rigid board
  split in `jp-bodies` for a future CPU viewer owner.

- Sprite projectile flight (#381, ADR 0137). The native game owns grip clearance, launch, recoil, flight, contact and the mass ledger. The CPU viewer needs a fixed-step caller, bounded body contacts and the energetic material effects from the WebGPU shell.

- Workshop contact and HUD (#418, #420–423, ADR 0144). The native runner owns contact immunity. Supply solver velocity changes to spray_damage and suspend simulation time while menus are open when adding a CPU player.

- Chamber flow (#455, ADR 0149). Carry section depth through divergence, the pressure matrix, occupancy and the mesh reaction. Use the same liquid samples for the front contour.

- Material volume (#456, ADR 0150). Keep the vessel bit with ground edits. Derive each floor and crest from the CPU raster's material IDs and depth runs, then shade matching bank spans before gas. No change to the solver.

ADR 0153 · Keep physical transit separate from projected coverage. A wall
can terminate a face only when the object is flush against it. Do not
stretch a lone grain up to an overhang. These are viewer-only rules.

ADR 0154 · Keep the final vapour debit and retirement in unsigned integer
mass units. The CPU viewer currently has no corresponding gas grid.
