# ZoldenGames: GPU particle physics (Simulario), 2026-10-07

Short version: the public record is thin. Zolden publishes videos, not write-ups. Almost nothing about solver internals, particle counts or timings is confirmed. Most of what follows is what the sources do say, plus clearly marked inference. No technique found here beats what the project already has; the useful part is a short list of things to check, not to copy.

## Who and what

Confirmed:

- Developer "Zolden" (X: @ZoldenGames), studio name Zolden Games. The Unity Asset Store publisher page for "Zolden" links a LinkedIn profile under the name Vladimir Govnov (inferred to be the same person; not stated anywhere I could read).
- Game: **Simulario**, a 2D physics sandbox on Steam (app 3343970), release listed as 2026, not out. "Every pixel, every object, every particle in the game is a simulated physical entity." Destructible worlds, dirt bikes, tanks, flight, diving, digging, rockets, explosives, a soft-body character that walks and fights, level editor, leaderboards. Gameplay was still undecided as of the April 2026 post ("I haven't decided on gameplay yet"). [Steam](https://store.steampowered.com/app/3343970/Simulario/), [80.lv overview](https://80.lv/articles/check-out-pure-math-turned-into-2d-physics-based-sandbox-game/)
- Engine and API: Unity, but physics is a single custom HLSL compute shader; CPU does init, input and `Dispatch()`. Rendering draws meshes straight from compute buffers, "a few draw calls", no CPU readback. Windows only (min RTX 950 per Steam). [80.lv](https://80.lv/articles/check-out-these-surreal-gameplay-mechanics-powered-by-custom-physics-engine), [80.lv blob](https://80.lv/articles/blob-2d-soft-body-simulation-with-3d-like-effect-fully-powered-by-gpu)
- Lineage: 2016 "Destructible Ground Simulation" asset (Unity 5.4, 62 KB, 18.40 EUR) and a Scorched Earth style tank game; later a Lennard-Jones "liquid metal" particle sim, a 3D particle physics engine (sausage-cutting machine demo), and Simulario. [Asset Store](https://assetstore-fallback.unity.com/packages/essentials/tutorial-projects/destructible-ground-simulation-done-with-compute-shader-76233), [Unity thread](https://discussions.unity.com/threads/gpu-computed-physics-based-remake-of-scorched-earth.437341/), [T2 sim](https://80.lv/articles/terminator-2-inspired-particle-simulation-built-in-unity/), [sausage](https://80.lv/articles/particle-based-sausage-cutting-machine-simulation)

## Methods

Confirmed:

- Everything is particles. In the 2016 thread the tank and the ground are made of identical particles joined by constraints/springs, 30,000 particles, written to RWTexture2D (so particle state lived in textures, not structured buffers). [Unity thread](https://discussions.unity.com/threads/gpu-computed-physics-based-remake-of-scorched-earth.437341/)
- Particle interaction in the later sim uses Lennard-Jones forces (short-range repulsion, longer-range attraction). [80.lv T2](https://80.lv/articles/terminator-2-inspired-particle-simulation-built-in-unity/)
- Soft bodies: Zolden's own words, "Just plenty of volume preservation and little spring forces." The compute shader for all physics had reached 3,000 lines when soft bodies landed. Rendered with a faux-3D shading effect. [80.lv blob](https://80.lv/articles/blob-2d-soft-body-simulation-with-3d-like-effect-fully-powered-by-gpu)
- Feature list (Steam / 80.lv): particle matter, soft bodies, rigid bodies, motors, jet engines, vehicles, explosions, destruction, a fluid and a volcano demo with static terrain. [volcano](https://80.lv/articles/volcano-like-eruption-made-with-unity-for-wip-indie-physics-based-game)

Inferred, not stated:

- Soft body = particle cluster with distance springs plus an area (2D volume) constraint, force-based rather than PBD/XPBD, probably explicit integration with small timesteps. Rigid bodies are likely the same particle clusters with stiff springs or shape matching. Neighbour search is probably a uniform grid (possibly sort-based); none of the sources say. Fluids are probably Lennard-Jones or SPH-like particle forces, not a pressure projection.
- Fracture/tearing: "destructible" implies springs breaking past a strain threshold. Unconfirmed.

## Performance and optimisations

Confirmed numbers: 30,000 particles on a mid-range card in 2016; Steam requirements RTX 950 minimum, GTX 1050 recommended (the listing says "RTX 1050"). That is all. No frame times, substep counts, solver iterations, sleeping, atomics or sorting are described in anything I could read. Confirmed technique: GPU-resident state and rendering from compute buffers, so zero readback and few draw calls.

Nothing about indirect dispatch, workgroup tiling or sleeping can be attributed to him.

## What we could take (ranked)

1. **Draw directly from simulation buffers, no readback.** Confirmed for him. We already render from GPU buffers in the viewer (per the project's GPU view); worth auditing only that no per-frame readback remains in the live path. Buys: nothing new if already true. Cost: an audit.
2. **Spring plus area-constraint clusters as a cheap soft-body family** (inferred). It is a different mechanism from the MAC-grid elastic continuum, and for small characters (a few hundred particles) a single dispatch per substep with no colouring, no multigrid. Buys: a possible second jelly/creature path for bodies that must couple to the pressure solve as moving terrain, where a rigid-ish particle cluster is simpler to rasterise into the grid than a continuum. Cost: violates "one mechanism, one contract", so it needs an ADR; explicit springs need tiny substeps for stiffness, which fights the 10 ms budget. Modest value; I would not do it unless the bodies work stalls.
3. **Lennard-Jones style pair forces for pixel-cluster contacts** (confirmed he uses them for particle interaction). Buys: a trivially parallel contact rule for the planned GPU pixel-cluster contacts (one gather per particle over 3x3 cells, no Gauss-Seidel colouring, so none of the 220 dispatches that make friction our 2.4 ms line). Cost: soft repulsion gives interpenetration and jitter under load, is not stable for stacking or sleeping exactly, and has no friction cone; it cannot replace the friction rows for grains. Possibly useful only for rigid-cluster contact before shock propagation exists. Low to moderate.
4. **Test scenes borrowed from his demos** (volcano, tank, sausage cutter, walking blob) as stress cases for coupling. Free; no cost beyond writing cases.

## What does not apply

- Explicit spring and force integration: we are implicit/projection based with conservation and exact-sleep requirements; stiff explicit springs would need far more substeps than the budget allows.
- Unity, HLSL, RWTexture2D particle storage, Windows-only: irrelevant to wgpu/WGSL, and structured buffers with integer atomics are what we want for determinism. Nothing here is deterministic by design as far as is known.
- Anything about sorting, tiling or sleeping: no evidence he does it, so nothing to learn from him there. Better sources for friction-row cost are the usual ones: fewer, larger colour tiles in workgroup memory (already the plan in ADR 0038).

## Sources

- X profile and posts (not readable): https://x.com/ZoldenGames, https://x.com/ZoldenGames/status/2043738162929791057 (search snippet only: "I'm making a physics simulation game. It's computed on GPU, allowing big dynamic destructible world. I haven't decided on gameplay yet, this video is a collection of experiments."), https://x.com/ZoldenGames/status/1924434739731017917, https://x.com/ZoldenGames/status/1928757603682890026
- Steam: https://store.steampowered.com/app/3343970/Simulario/
- 80.lv: [soft body blob](https://80.lv/articles/blob-2d-soft-body-simulation-with-3d-like-effect-fully-powered-by-gpu), [sandbox overview](https://80.lv/articles/check-out-pure-math-turned-into-2d-physics-based-sandbox-game/), [surreal mechanics](https://80.lv/articles/check-out-these-surreal-gameplay-mechanics-powered-by-custom-physics-engine), [volcano](https://80.lv/articles/volcano-like-eruption-made-with-unity-for-wip-indie-physics-based-game), [sausage cutter](https://80.lv/articles/particle-based-sausage-cutting-machine-simulation), [ground sim](https://80.lv/articles/satisfying-particle-simulation-that-makes-you-want-to-touch-it/), [T2 sim](https://80.lv/articles/terminator-2-inspired-particle-simulation-built-in-unity/)
- Unity forum, 2016: https://discussions.unity.com/threads/gpu-computed-physics-based-remake-of-scorched-earth.437341/
- Asset Store: https://assetstore-fallback.unity.com/packages/essentials/tutorial-projects/destructible-ground-simulation-done-with-compute-shader-76233
- Search hit, unread: YouTube "I Built a GPU Softbody Physics Engine from Scratch", https://www.youtube.com/watch?v=9S6lJj0yRe4 (not confirmed to be his channel)

## Could not access

- x.com (HTTP 402) and a nitter mirror (connection refused): no tweet text, replies or timeline beyond search snippets.
- YouTube page content (only footer returned), so no video descriptions, chapters or transcripts. The most likely place for real technique detail is any devlog video, and it is unread.
- LinkedIn (999). Reddit, itch.io, GitHub, Patreon and Hacker News turned up nothing by search under this name.
- 80.lv mentions a "detailed technical article" on his 3D engine; I did not find its URL.
- All 80.lv summaries came through a summarising fetch, not raw page text, so quotes are as relayed.
