# Weapons in the sandbox: bullets, laser, rockets, grenades, explosions, wind

Robin, 4 Nov 2026, to start once the Astra fixes land (perf-stability, #97 to #108). Epic pixel-game-4#109, parts #110 to #115.

> real bullets from a gun (another menu option that becomes ability to turn cursor into a directional weapon) ...
> focused laser weapon (vary in diameter and intensity) ... rockets, grenades - both should embed based on force and
> material it hits ... rocket explodes immediately, leaves realistic smoke trail, grenade fired from launcher embeds,
> flashes three times. explosions should be very realistic, force based, realistically deform landscape or e.g.
> affect water. do all necessary pressure etc calcs ... option to adjust explosive amount within projectiles.
> velocity affects laser strength

## What already exists

- **`crates/play`:**
  - `guns.rs` reads `data/guns.toml`: rifle, shotgun and grenade, each with mass, speed, spread, pellets, a fuse,
    and fragments.
  - `flight.rs` owns everything in flight.
  - `impact.rs` holds the round against matter.
- **ADR 0066, impacts by force (proposed, #36).** A round is a body slowed by what it is in. It uses the packed
  ground and cell-at-a-time breaking from ADR 0064. `crates/webgpu/src/strike.rs` still holds 0064's feel
  constants; 0066 replaces them.
- **The blast demo,** `public/demo/`, rifle and lava plasma (#2). The sandbox viewer has no weapon tool.
- **The air grid and smoke (ADR 0052), heat (ADR 0045 and 0082) and the overhead band for ballistic spray (ADR
  0078).**

## Prerequisites: why it waits for the fixes

An explosion hands out large speeds. Today one fast particle multiplies every substep of the whole world (Astra
P1), impacts create energy (S1 and S4, #89), and a runaway GPU job freezes macOS. Weapons go in once:
- the energy ledger shows contacts and friction are dissipative (astra-contact)
- fast spray no longer drives the global substep count, either through P1 or by handing it to the ballistic band

Until then, every blast case runs with a speed guard.

## The tool

There is a new palette group, **Weapons**. Choosing one turns the cursor into the weapon:
- Press to set the muzzle, drag to aim, and the direction is drawn as a line.
- Release fires a single shot. Hold fires at the gun's rate.
- A slider sets the explosive charge in grams of TNT equivalent, for rockets and grenades.
- A second slider sets the laser's diameter and power.

This is a default; Robin redirects if he wants the muzzle fixed at an edge or on the character.

## 1. Bullets (#110)

- The rounds come from `data/guns.toml` (rifle, pistol, shotgun), each with a measured mass, muzzle speed and
  source. The differences between guns stay small, as Robin expects.
- Flight uses `play::flight` with drag (G7 form factor) relative to the local air (wind, section 6) and gravity, one engine tick
  per step.
- Hits follow ADR 0066 and are taken to accepted:
  - Deceleration by the drag and strength of the material the round is in.
  - Penetration depth is checked against measured values: a 7.62 ball round goes about 12.6 cm into sand.
  - Momentum lost by the round goes to the matter as force, never as an assigned velocity.
  - Ricochet comes from angle and strength.
- Water gets a cavity and splash from that momentum.

## 2. Laser (#111)

- It is a beam of power P (W) and diameter d.
- Energy goes into matter as heat through the heat system (ADR 0045):
  - absorbed along the ray by each material's absorptance
  - melting and vaporising through the phase changes that already exist (ADR 0057)
  - stone needs a melt point, which lava already implies
- **"Velocity affects laser strength"** is read as the sweep speed: energy per area is P / (d v), so a slow sweep
  burns deeper. The speed of light is not a variable here. This is the reading to confirm with Robin.
- The look is a bright core with glow (ADR 0083), and the vapour comes off as smoke or steam.

## 3. Rockets (#112)

- A rocket is a body with mass, thrust and burn time: an RPG-7 class, 2.6 kg at about 115 m/s, motor to about
  300 m/s.
- The smoke trail is exhaust put into the air grid as hot gas and soot (ADR 0052), so it rises, drifts and fades by
  the air's own physics.
- The fuze is impact: on contact it detonates at once.
- Embedding comes before detonation: the nose goes in by ADR 0066's deceleration for the frames before the fuze.

## 4. Grenades from a launcher (#113)

- 40 mm, 0.23 kg, 76 m/s, about 32 g of explosive by default.
- In flight it is a body: it bounces and rolls through ADR 0017's contact and friction, not the page's fixed
  coefficients (review finding 6, #19).
- It embeds when the impact force beats the material's strength: soft ground or sand takes it, rock bounces it.
- It flashes three times, then detonates.

## 5. Explosions (#114): the core of it

A charge of W kg TNT equivalent releases W x 4.184 MJ.

The plan is **scaled-distance blast loading with occlusion, plus cratering and water, in an energy account**.
Rejected: a fully compressible air solve, which costs too much for this budget.

- **Blast:**
  - Peak overpressure and positive-phase impulse come from Kingery-Bulmash fits as functions of the scaled
    distance Z = R / W^(1/3) (Hopkinson-Cranz).
  - The impulse is delivered over the positive phase as force on matter cells, along rays from the centre.
  - It is attenuated by what each ray crosses, so a wall shadows what is behind it.
- **Cratering:** a packed cell breaks when the impulse or pressure exceeds its strength (ADR 0064 and 0066). Broken
  cells become loose debris with the momentum they were given. Crater size is checked against empirical scaling,
  apparent crater radius about 0.8 W^(1/3) m in dry soil for a surface burst.
- **Water:** the impulse goes into the pressure solve as a source at the burst, a short volume injection for the
  gas bubble. The water then lifts, a plume and a spray dome come from the momentum, and the bubble rises.
- **Air:** the fireball and smoke go into the air grid as hot gas, and a flash goes into the look. The pressure
  wave is not drawn: this is a 2D sandbox, and the debris shows it.
- **Fragments:** the existing frag rounds in `guns.toml`, flown as rounds.
- **Accounting:** kinetic energy handed to matter plus heat plus broken-bond work must not exceed the charge's
  energy. Each mechanism has a band. A test fails on any total that rises.

## 6. Wind (#115)

Robin, 4 Nov: *"need to also incorporate wind here to affect projectiles"*.

- **The source is the air grid (ADR 0052).** Its stable-fluids velocity is already there. Wind is a far-field
  velocity: a setting, a slider in the weapons group (m/s, signed, with optional gusts from a seeded noise in
  time), applied where air enters the box at its sides and top in `air.wgsl` `vat`. The air then flows round
  terrain and blocks by its own solve, so there is shelter behind a hill and speed-up over a crest.
- **Projectiles feel the air they are in.** Drag uses the velocity relative to the local air, sampled from the
  grid at the round's position: F = 1/2 rho C_d A |v - u| (v - u). Nothing else changes, so:
  - a rifle round barely drifts over the sandbox's tens of metres, as it should
  - a grenade at 76 m/s drifts visibly
  - a rocket weathervanes into the wind while the motor burns (the fin force acts behind the centre of mass)
  - fragments, which are light and slow, drift most
- **Free, through the same grid:** the rocket's smoke trail, the fireball and blast smoke drift and shear with it.
- **The laser is not moved by wind.** Its vapour plume is, which carries the glow and the smoke off the burn.
- **Not in this step:** wind pushing loose matter (sand, spray, water surface). It is the same coupling, a drag
  term on particles from the air velocity, but it touches the whole world and its budget; ticket it separately.
- **Measure:** crosswind drift of a 7.62 round at 100 m against published drift tables, and grenade drift against the drag model computed by hand.

## Measures (cases)

- Penetration depth by round and material, against published values.
- Laser burn depth against P / (d v).
- Rocket trajectory and trail rise.
- Grenade embed or bounce by material.
- Crater radius and depth against W^(1/3) scaling.
- Water plume height.
- Crosswind drift by round, and smoke-trail drift with the air.
- The blast energy ledger.
- A speed guard in every blast case, and the frame budget for a 1 kg burst.

## Order

The explosion model (5) first, because rockets and grenades both need it. Then bullets (1), whose penetration model
is shared with embedding. Then rockets (3) and grenades (4). The laser (2) is independent and can run alongside. Wind (6) goes in with the first flown round, since it is a term in the same drag.
