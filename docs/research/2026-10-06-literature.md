# Literature: speed, grains at rest, grains in water, learned methods

2026-10-06, Robin: "look up all related research ... any recent developments especially with AI-boosted research that
might give us significant gains". Ranked by what each could buy here, given our principles (exact mass, determinism,
physics as the tests) and our scale (thousands to tens of thousands of cells, not millions).

## Speed

- **Threads in wasm.** wasm-bindgen-rayon puts rayon on Web Workers over SharedArrayBuffer; needs nightly Rust and
  the COOP/COEP headers (`Cross-Origin-Opener-Policy: same-origin`, `Cross-Origin-Embedder-Policy: require-corp`) on
  Caddy. Their demo goes 273 to 87 ms on all cores. https://github.com/piotr-roslaniec/wasm-bindgen-rayon
- **Deterministic scatter.** The two known routes to bit-exact parallel sums: fixed-point accumulation, or a fixed
  work assignment (colour partitions, so no two threads write a node in the same pass). Noita's engine threads
  32 x 32 chunks in checkerboard passes and updates only dirty rectangles, the same shape as our settle tiles.
  https://nvidia.github.io/warp/stable/user_guide/execution_and_performance/deterministic_execution.html,
  https://80.lv/articles/noita-a-game-based-on-falling-sand-simulation/
- **GPU particle-grid transfers.** Fei, Huang, Gao 2021: 1.7 to 8.6x over earlier GPU MPM, 1.33M particles at 68 fps
  on four V100s. Our GPU path (ADR 0011) is the place for it. https://arxiv.org/abs/2111.00699
- **Simulate coarse, draw fine.** Interactive High-Resolution Simulation of Granular Material (2023): a small particle
  set simulated accurately, then upsampled without artifacts; 500k particles interactive on a CPU.
  Halving the sim resolution under a 1.5 cm drawn pixel is 4x fewer particles and cells.
  https://arxiv.org/abs/2308.01629
- **Hybrid continuum and discrete.** Yue et al. 2018: continuum where safe, discrete grains where needed, 6.8x over
  all-discrete. Relevant later, for splashes and single grains. https://par.nsf.gov/servlets/purl/10184303

## Grains at rest (our surface creep)

- **Solve pressure and friction together.** Daviet and Bertails-Descoubes 2016: the exact non-smooth Drucker-Prager
  criterion with a varying volume fraction, solved as one cone complementarity problem like rigid-body contact; it
  keeps the normal-tangential coupling exact at every step and holds heaps and silos. Ours solves the projection,
  then friction, then lets the density correction move matter again: three passes that each undo a little of the
  others, which is the creep's likely mechanism. https://elan.inrialpes.fr/people/bertails/Papiers/mpmGranular.html
- **The original candidate A.** Narain, Golas, Lin 2010 solve internal pressure and frictional stress fully, with
  unilateral incompressibility (grains resist compression, not separation). https://gamma.cs.unc.edu/granular/
- **Rest at yield has no margin.** An open engine (emerge-engine, Aug 2026) hit the same creep: settled piles sit
  exactly at the yield surface and noise walks them flat. Their fix, a Cundall-style kinetic damping on settled
  matter, held 29.6 deg over 100k steps. Our 3 deg static/dynamic split did not help, but it was a gate on the limit,
  not damping of the stuck region. https://github.com/erematorg/emerge-engine/issues/28
- **Grain-scale homogenisation.** Chen, Ly, Wojtan 2025 fit continuum sand from grain simulations, and their 2024
  primal-dual non-smooth friction converges quadratically on tightly packed piles. Reference if PGS proves the limit.
  https://visualcomputing.ist.ac.at/publications/

## Grains in water (sand-on-water WRONG)

- **Granule-in-Cell** (Tang et al., Apr 2025): granules as a transport flow through the fluid's PIC grid with exact
  volume preservation; captures settling, migration, plugging. The closest fit to our pixel-per-grain world.
  https://arxiv.org/abs/2504.00745
- **Multi-species MPM** (Tampubolon et al. 2017): sand and water as two continua with Darcy drag between them; sand
  sinks and water percolates. https://math.ucdavis.edu/~jteran/papers/PGKFTJM17.pdf

## Learned and AI-assisted

- **Neural preconditioners for the pressure Poisson solve.** The best (Lyu et al., ICLR 2026) beats prior neural
  preconditioners 5 to 10x but only matches tuned geometric multigrid, 1.03 to 1.26x, at 16 to 64M unknowns. We
  already use multigrid PCG and have far fewer cells: not worth it.
  https://people.iiis.tsinghua.edu.cn/~taodu/multigrid/lyu2026multigrid.pdf, https://arxiv.org/abs/2310.00177
- **Learned simulators (graph networks).** 145 to 5,000x over CPU MPM for granular flows, but approximate: no exact
  mass, no determinism across devices, drift over long rollouts, and the laws can't be the tests. They contradict
  brief 3.5. https://arxiv.org/abs/2211.10228, https://arxiv.org/abs/2311.07416
- **Learned subgrid corrections** (a coarse solver plus a network correction, 2025 and 2026): the respectable version
  of simulate-coarse; still needs a network at runtime and gives up exactness. Park.
  https://arxiv.org/abs/2102.01010, https://arxiv.org/html/2601.16598
- **LLM agents that optimise kernels** (Astra, AutoKernel, 2025 to 2026): 1.3x average on real kernels, far more on
  naive PyTorch baselines. The usable lesson is the loop they run (profile, change, verify bit-exact, repeat), which is
  how this project already works. https://arxiv.org/abs/2509.07506
- **AlphaEvolve-style discovery** has found better small algorithms (4 x 4 matrix multiply in 48 products), not
  better physics solvers. Nothing to take yet. https://arxiv.org/abs/2510.06056

## What follows for us

1. Threads, native and wasm, on fixed partitions (no thread-count dependence). Expected 2 to 4x in the browser.
2. Simulate coarser than we draw: matter at 3 cm under a 1.5 cm drawn pixel, if the look survives a filmstrip.
   Up to 4x, multiplied with threads.
3. The creep: damping the stuck region, then a coupled pressure-friction solve (Daviet) if that falls short.
4. Sand in water: Darcy drag between the grain and liquid phases in the slip mechanism, after Tampubolon and
   Granule-in-Cell.
