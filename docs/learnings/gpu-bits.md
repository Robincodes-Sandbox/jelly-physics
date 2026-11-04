# GPU bits: what keeps a hash and what does not

## A shader edit that is exact in arithmetic can still move the bits (2026-10-07, ADR 0037)

The density-weighted gradient `vel -= w * (phi_b - phi_a)` with `w` exactly 1 on every face (checked by setting any
face with `w != 1.0` to 50 m/s: the run was unchanged) gives different bits from the old `vel -= phi_b - phi_a`. Metal
compiles with fast math, which may reassociate `vel - (b - a)` into `(vel + a) - b`; the multiply stops it. A branch
`if (w == 1.0) { vel -= dphi }` does not help: the compiler merges the branches. Every other weighted kernel (scatter,
face velocities, coefficients, CG's Laplacian) kept the old bits.

So "bit for bit as before" holds per compile, not per formula. To prove an edit leaves a path unchanged, bisect by
reverting one kernel at a time against a recorded series (`jp series 0 0.1 30 2 --gpu`, `diff`), and prove the
values themselves with a blow-up probe like the one above. The physics is then the same and the bits are the new
compile's; the dam break bands moved in the third decimal (front 1.605 to 1.592 sqrt(gH)).

## A shader that fails to compile shows only as "view phase went unstamped" (2026-10-08, ADR 0050)

WGSL reserves more words than it uses (`smooth`, `from`, and the rest of its long reserved list), and a module made
by concatenating files fails on a name defined twice (`NONE` as a `u32` in one, an `f32` in the next). The error is
held in `live.failed()`; a harness that does not check it after `show` reports only that a phase's timestamps never
arrived. `flatsbench` now checks it. Check `failed()` in any new example first.

## Few threads with long loops: precompute in parallel, march with loads (2026-10-08, ADR 0050)

The 3D look's column march is a thread a frame column, about 1,200 threads: too few to hide memory latency. With
each step's height, slope and 24-step shadow inside the march it cost 5 to 11 ms; the same work as a separate pass
over every (step, column), with the march reading one entry a step, cost 1 ms. The image was the same.
- Browser WebGPU allows ten storage buffers a shader stage on this Mac; native wgpu allows more, so an eleventh passes
  every native test and kills the solve only in the browser, where Chrome reports it as a warning and falls back to the
  CPU (#118, 2026-11-04). `Gpu::module` asserts ten; viewer-check fails a GPU URL whose status says "not webgpu".
