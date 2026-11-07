# One physical system: moving things against matter

Audit for pixel-game-4#208, 6 Nov 2026. Read-only. Master is cited as `file:line`; the unmerged `objects` branch
(Codex, ac26dec..bdd91fc, the 1b checkpoint, not run on the GPU) is cited as `objects:file:line`.

Robin, 6 Nov: *"everything, machines and vehicles and weapons and projectiles we build, they're all part of the same
physical system. And they can even react to the heat and temperature and friction of things. Like they could get
stuck in honey, they could get stuck in tar on a wall, and if there's nothing on the wall it would bounce off it."*

## Where things stand

Five separate motion paths touch matter today, and each has its own idea of what matter is:

- Rounds (bullets, buckshot, fragments): `Flight::step` into `strike_wet` (`crates/play/src/flight.rs:166`,
  `crates/play/src/impact.rs:276`). The best of them: Poncelet in solids and grains, Schiller-Naumann drag in
  liquid with density and viscosity, momentum shared back into the matter.
- Grenades on master: `nade_step` (`flight.rs:262`), its own hand-made law. It sees only Ground and Grains
  (`flight.rs:288-291`), so liquid is air. This is #207.
- Munition objects on `objects`: `object::step::step` into `object_strike` (`objects:crates/play/src/impact/object.rs:12-48`),
  then a handover to Bodies when calm (`objects:crates/play/src/object/step.rs:128-140`). Two-way heat with matter
  cells (`objects:crates/gpu/src/shaders/object_env.wgsl:41-48`) and cook-off (`objects:.../object/step.rs:143`).
- Bodies: rapier contact with per-material friction and restitution (`crates/bodies/src/lib.rs:79-104`), and inside
  the matter the pressure solve with body velocity as an unknown (ADR 0042), which gives buoyancy and pressure drag.
- Overlays that are not physics: debris (`public/viewer/debris.js`) and sparks (`public/viewer/guns.js:216-227`).
  The character controller (`crates/character`) is a fourth idea again and is not wired into the play shell.

Beans (ADR 0086) are the exception that already meets the requirement: they are MPM particles held in shape by
shape matching, so they get every matter behaviour for free.

## Matrix

Key: **real** (file:line), **branch** (on `objects`, unmerged, GPU-unverified), **planned** (doc and section),
**missing**, **n/a**. One row per moving thing, one column per behaviour.

| Thing | Bare ground: bounce, friction | Grains: penetrate, roll, bury | Liquid drag | Buoyancy | Viscous capture (honey, tar on a wall vs a bare wall) | Heat both ways, cook-off | Momentum into the matter | Temperature changes behaviour |
|---|---|---|---|---|---|---|---|---|
| Bullets, pistol and rifle | real `impact.rs:384-412` (restitution plus glance; no friction coefficient) | real `impact.rs:420-445` Poncelet; loose grains skipped `impact.rs:414` | real `impact.rs:332-375` (`liquid_cd`, rho, mu, `Wet` tumbling) | missing | missing | missing (`Round` has no temperature, `flight.rs:34`) | real, `share()` with crown and splash | missing |
| Buckshot | same as bullets | same | same | missing | missing | missing | real | missing |
| Fragments | same path, spawned as Rounds `flight.rs:215-230` | same | same | missing | missing | missing (they leave a detonation hot and arrive cold) | real | missing |
| Grenade, master | real but hand-made: restitution `flight.rs:336`, constant roll `NADE_ROLL` `flight.rs:19,349-350` | real `meet`/`seat_in` `flight.rs:295-325`; grains restitution forced to 0 `flight.rs:301` | missing `flight.rs:288-291` (#207) | missing | missing | missing | missing (wake bubbles only, `flight.rs:203`) | missing |
| Grenade and rocket, objects | branch: reflect at restitution `objects:impact/object.rs:24-27`; tangential cap in plans/objects.md "Fast flight, impact, then calm contact" but no mu in the code; rapier friction after handover | branch `objects:impact/object.rs:29-42`; loose cells let the mask through `objects:object/step.rs:111-116` | branch: liquid contacts `objects:object/contact.rs:33`, but Poncelet with `CD_SOLID` and no viscosity `objects:impact/object.rs:29` | branch via handover `objects:object/step.rs:128-140` into ADR 0042 | missing | branch two-way with matter cells `objects:object_env.wgsl:41-48`, cook-off `objects:object/step.rs:143`; no air convection (plans/objects.md "1b native checkpoint"); terrain adiabatic | branch `share()` with `crown: 0.0` and grains' radial share in liquid `objects:impact/object.rs:33-42`: no splash | branch: cook-off temperature only |
| Laser | n/a | n/a | n/a | n/a | n/a | real one way into matter; never heats an object, so no laser cook-off | n/a | n/a |
| Debris | real but one constant for every material: `BOUNCE 0.3, SLIDE 0.6` `debris.js:22` | missing (lies on sand as on rock); debris branch unburies (#144) | missing, wake only `debris.js:79-86` | missing; planned #206 | missing | missing (`hot` is a look flag) | missing (visual only) | missing |
| Sparks | missing, no collision `guns.js:216-227` | missing | missing | missing; planned #206 | missing | missing (a spark never ignites anything) | n/a | missing; counts fixed, not by material `impact.rs:81-82` |
| Characters | real sole friction per material `crates/character/src/ground.rs:40-67` (not wired) | grains block like rock `ground.rs:29-33`; no sinking | missing, liquid is clear `ground.rs:29-33` | missing | missing (liquid sole friction is 0) | missing | missing | missing |
| Bodies (crates, the planned tank) | real `crates/bodies/src/lib.rs:79-104` (tan of friction angle, restitution) | real through the pressure solve (ADR 0042); burial untested | pressure drag only; no viscous stress on body faces (`grid.wgsl:26` makes body cells SOLID, `viscosity.wgsl:3,129` holds them at zero) | real ADR 0042 (wood floats, measured); heave underdamped, a body on the floor under liquid stays down | missing; honey sees a moving body as a still wall | missing (`object_env` covers Projectiles only; ADR 0082 pairs matter cells only) | real, two-way through the pressure solve | missing |
| Tank | planned: plans/objects.md "Mounts, intent and the toy tank" (friction-capped traction) | planned via Bodies | planned via ADR 0042 ("the steel hull sinks") | planned via ADR 0042 | missing | missing; the thermal network covers munitions only | planned via Bodies | missing |
| Beans | real (MPM boundary) | real (MPM; bean is a granular row) | real (MPM) | real (MPM) | real for liquid against beans; no adhesion to bare ground | real (ADR 0082 pairs) | real | real (material rows, melt and set) |

The grounds have no coating state, and as it turns out none is needed: tar on a wall is tar particles sitting
against ground cells, one or more 1.5 cm pixels thick. A contact law can read the coating by looking along the
normal. Only films thinner than a pixel need the sub-cell wet film in #170.

A correction on #207: a 230 g, 40 mm by 75 mm grenade averages about 2,440 kg/m3, so lying on the pool floor is the
right ending. What is wrong is how it gets there: no splash, no slowing in the oil or the water, no wobble on the way
down. At 76 m/s with a real drag law it should lose most of its speed in the first metre (decay length
m / (0.5 cd rho A) is about 0.37 m at cd 1), splash on entry, and settle onto the floor slowly.

## One law, two evaluators

Yes, one contact and exchange law can cover every moving thing. It needs two evaluators because the grid can't
resolve a 4 g round at 900 m/s, but both evaluators should carry the same physics and read the same material rows.

**The discrete evaluator, owned by Flight.** Anything ballistic: rounds, fragments, munition objects, and debris and
sparks once #206 makes them native. One function in jp-play's impact module: given a contact (area, mass, velocity,
temperature, the material it is made of) and the cell met (Kind and Props, and the film depth along the normal), it
returns the impulse, the heat exchanged, the momentum handed to the matter, and whether the thing is captured. Rounds
already have most of it in `strike_wet`; `object_strike` is a second, weaker copy of the same idea, and `nade_step`,
`debris.js` and the sparks are third, fourth and fifth copies. They should all call the one function.

**The continuum evaluator, owned by Bodies.** Once coupled, the matter is the law: pressure through ADR 0042, and
(missing today) viscous stress, which means body faces in `viscosity.wgsl` take the body's own velocity as a moving
wall instead of zero, and the body force sums in `bodies.wgsl` add the viscous traction. Heat for bodies is
`object_env` generalised from Projectiles to every body, which the tank needs anyway.

**The handover rule is the seam.** ADR 0096 hands over when calm (`Matter::calm_m_s()`, 7.2 m/s at high). It should
also hand over when captured, so that "stuck in tar" is a coupled body held by the matter rather than a flag
Flight has to keep. `objects:object/step.rs:128-140` already needs no Ground contact to hand over, so this is
a one-condition change.

Characters sit on the Bodies side: their box should take the same drag, buoyancy and sole friction as a body
rather than `fits()` treating liquid as clear.

Special cases that go once the law is shared:

- `NADE_ROLL` (`flight.rs:19`), `embed_share` (`flight.rs:298`), grains restitution forced to 0 (`flight.rs:301`),
  `impact_fuze` and `fuse_on_contact` as flight behaviour (already removed on `objects`).
- `CD_SOLID` used for liquid in `object_strike` (`objects:impact/object.rs:29`), and `crown: 0.0` there.
- `RICOCHET_KEEP_MIN/GLANCE/MAX` and `RESTITUTION_DEFAULT` (`impact.rs:44-50`) once every material carries
  restitution and a friction angle.
- `BOUNCE`, `SLIDE`, `STICK_PX_S` (`debris.js:22`); `SPARKS_STOP`, `SPARKS_RICOCHET` (`impact.rs:81-82`).
- `liquid_trail` (`crates/webgpu/src/strike.rs:300`) as a wake-only path for overlay fragments.
- The character's `fits()` over `solid()` only (`crates/character/src/ground.rs:29-33`).
- `holds_weight` on the rocket motor (`crates/play/src/rocket.rs`), which is gravity against thrust and belongs
  in the same force sum.

## Gaps, ranked by how much Robin would notice

1. **The grenade ignores liquid and makes no splash.** Law: Poncelet with r = 0 in liquid, cd from `liquid_cd`
   (Schiller-Naumann, `impact.rs:253`) using the cell's density and viscosity, momentum shared with a crown like
   `strike_wet`; Archimedes after handover. Owner: Codex, objects (#207). The branch has the contact; it needs
   `liquid_cd` in place of `CD_SOLID` and a non-zero crown.
2. **Nothing sticks in tar or honey, and a bare wall and a tar-coated wall behave the same.** Law: the wet-collision
   Stokes number St = m v / (6 pi mu a^2) (Davis, Serayssol and Hinch 1986; Joseph et al. 2001, J. Fluid Mech. 433).
   Below St_c of about 10 it does not rebound; above it, e_wet = e_dry (1 - St_c / St). The launcher grenade into
   tar (1e5 Pa s) gives St of about 0.02: stuck. Into honey (7.4 Pa s) St is about 300: it bounces, softly. On a
   bare wall there is no film, so dry restitution and Coulomb friction. Holding on a vertical wall afterwards is
   film shear: slide speed v = m g h / (mu A). A 3 mm tar film gives about 2e-5 m/s (stays put); honey gives about
   0.3 m/s (slides off). Settling in a pool is Stokes: about 1e-5 m/s in tar, 0.1 m/s in honey. No new material
   columns needed. Owner: Codex, objects, for the discrete side, since it is the same function as gap 1.
3. **Debris and sparks are drawings.** One bounce for every material, they pass through liquid, sparks go through
   walls, and counts are fixed. Law: the same exchange function with the material's restitution and friction angle;
   counts from the material's debris row. Owner: the #206 Claude branch, which should call the shared function
   rather than write a sixth copy.
4. **Bodies feel no viscosity.** A crate dropped in honey sinks as if it were water of honey's density, and the
   tank will drive through tar. Law: a moving-wall boundary at body faces in the viscous solve, and viscous
   traction in the body force sums. Owner: a separate Claude branch (GPU, `viscosity.wgsl`, `bodies.wgsl`).
5. **Heat only half reaches objects.** No laser cook-off, fragments arrive cold, debris "hot" is a look, bodies
   carry no heat, and nothing ignites because no material has an ignition temperature. Law: the ADR 0082 contact
   law, `q = dT e1 e2 / (e1 + e2) / sqrt(pi t)`, applied at object faces; the laser deposits onto a mask it crosses.
   Owner: Codex for munitions and the laser (the thermal network is theirs); bodies and an ignition column on a
   separate Claude branch.
6. **Bounce and roll on bare ground use constants.** `NADE_ROLL` on master, no mu in `object_strike`. Law: Coulomb,
   tangential impulse capped at mu times the normal impulse, mu = tan of the friction angle as rapier already uses.
   Owner: Codex, objects.
7. **Characters treat liquid as air.** Invisible today because the controller is not wired in. Owner: a separate
   Claude branch when the character lands.
8. **Terrain is adiabatic.** A hot casing against a bare rock wall loses nothing to it. Rarely visible. Owner: a
   separate Claude branch; it needs terrain heat state.
9. **Contact ignores the cell's temperature.** Warm tar should let a grenade through, cold tar should catch it.
   Owner: separate, after gap 2, if `Props` gains a temperature-dependent viscosity.

## Draft addendum for Codex

> Every moving thing should be part of one physical system, so `object_strike` should become the shared contact
> law rather than a second copy of `strike_wet`. Three changes on the objects branch:
>
> First, liquid. Replace `CD_SOLID` with `liquid_cd` using the cell's density and viscosity, and share momentum with
> a crown as `strike_wet` does, so a grenade entering water slows and splashes. It should still sink: at about
> 2,440 kg/m3 it ends on the pool floor, slowly.
>
> Second, viscous capture. Compute the wet Stokes number St = m v / (6 pi mu a^2) from the cell met, where the
> coating is the run of liquid cells along the normal before ground. Below about 10 there is no rebound; above, the
> restitution is e (1 - 10 / St). On a bare wall use dry restitution and Coulomb friction, mu = tan of the friction
> angle, which also removes the need for `NADE_ROLL`. Tar gives St of about 0.02 and catches the launcher round;
> honey gives about 300 and lets it bounce softly.
>
> Third, hand over to Bodies when captured as well as when calm. Then "stuck in tar" is a body held by the matter,
> with no flag in Flight to keep. That holds only once bodies feel viscous stress, which a Claude branch is adding
> (moving-wall boundary in `viscosity.wgsl`, traction in the body force sums); until it lands, a captured body sinks
> through tar like dense water, so keep Flight's capture working on its own until then.
>
> Leave the viscous stress on body faces, debris and sparks to the Claude branches; they will call the same
> function. Please keep its signature open for temperature and an ignition threshold later.

## Sources read

Master: `crates/play/src/{flight,impact,rocket,lib}.rs`, `crates/play/src/impact/cells.rs`,
`crates/webgpu/src/strike.rs`, `crates/bodies/src/{lib,mask}.rs`, `crates/character/src/{controller,ground}.rs`,
`crates/gpu/src/shaders/{grid,viscosity,bodies}.wgsl`, `crates/gpu/src/beans.rs`, `public/viewer/{debris,guns}.js`,
`data/{guns,materials}.toml`, ADRs 0042, 0082, 0086, tickets #170, #184, #186, #189, #206, #207.
Objects branch, read through `git show`: ADR 0096, `docs/plans/objects.md`, `crates/play/src/object/{step,contact}.rs`,
`crates/play/src/impact/object.rs`, `crates/gpu/src/shaders/object_env.wgsl`, the `data/guns.toml` diff.
Debris branch: `public/viewer/debris.js`, `docs/plans/debris.md`. `docs/plans/weapons.md` (RPG) was not read in full.
