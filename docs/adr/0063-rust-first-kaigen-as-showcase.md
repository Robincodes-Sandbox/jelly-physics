# 0063 Rust first: the game is built here, Kaigen mirrors it as a showcase

Status: accepted, 2026-10-25. Robin agreed: "Let's proceed with the rust implementation of this game".

## Context

`~/Projects/kaigen-game-1` ported this engine's 2D set onto Kaigen in 41 minutes (76 WGSL entry points generated to
Kaigen GLSL, `crates/gpu` mirrored in C file for file). Its dam break matches `crates/gpu/examples/kaigen_dam.rs`. The
port was written so it can come back (`kaigen-game-1/pixel/PORT.md`). The question was whether the game should then
move to Kaigen.

What we learned about Kaigen (2026-10-25):

- **Community:** active, but one person as far as anyone can see. All 8 public repos are commits by the founder,
  Gabriel Dechichi, with a new demo every week or so. The largest has 22 stars; the org has 19 followers. There is no
  Discord, Reddit, HN or YouTube presence, and the only outside users are replies on X.
- **Licence:** the closed beta agreement (kaigen3d.com/beta-agreement, dated 2026-09-28) says:
  - no commercial use (s.4); free public "Showcase Use" is allowed, and you own your code and builds (s.11.2);
  - Kaigen has no obligation to release a commercial version (s.23);
  - you may not use the software or its confidential information to "design, build or improve any game engine,
    runtime… that competes" (s.7(i));
  - builds stop after 30 days without a licence check, and a key can be revoked at any time; published builds don't
    check the key;
  - licence checks and crash reports can't be turned off.
- **Our key** (activated 2026-09-26) expires 2027-02-04.
- **Fit:** Kaigen's strength is an AAA renderer and native speed. The game is a flat Limbo silhouette on a pixel grid,
  and its expensive part is this engine's sim. Kaigen would earn its place in rig skinning, the lighting of the
  creatures in the background, and one build for web, mobile and desktop.

## Decision

- **This repo is canonical.** New sim and game work lands here first, in Rust and WGSL. That covers the character
  controller on the solid-pixel grid, bodies stamped from the character's render, breakable and meltable solids, and
  the massive-level tiers.
- **Kaigen mirrors, never leads.** kaigen-game-1 ports changes over from here (PORT.md, "to move up a version") to
  build showcase demos. No engine feature is developed there first and ported back, which keeps clear of s.7(i).
- **The scratchpad's split stands:** the game gets its own repo on the `jp-*` crates once it outgrows `public/demo/`.
- **Decision point:** before 2027-02-04, or sooner if Kaigen publishes commercial terms. Either stay with Kaigen for
  the game's renderer, or move the game's rendering to Bevy (open source, wgpu like us, skinning, glTF, WebGPU). Bevy
  would need no port of the sim.

## Consequences

- The Kaigen showcase lags this repo by one port step, which is small, because the C is a line-by-line mirror and the
  kernels are generated.
- Moving off Kaigen loses only kaigen-game-1's game code (rig, rendering, gameplay), never the engine.
- `kaigen-game-1/docs/CHARACTER.md` is the character design whichever side renders it; the controller and the body
  stamp are built here.
