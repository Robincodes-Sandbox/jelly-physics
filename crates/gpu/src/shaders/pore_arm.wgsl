// Which pore passes run this tick (pixel-game-4#193, pore.rs): after slot 1's kernels, one thread per later slot
// reads the mark slot 1's gather left (pore.wgsl `mark`), clears it for the next tick, and writes that slot's KERNELS
// dispatches' workgroups: the full counts where its liquid is in the world, none where it is not. A world of water
// alone runs one pass.
@group(0) @binding(2) var<storage, read_write> pres: array<atomic<u32>>;
// Per slot from 2, KERNELS sets of (x, y, z, pad): clear, gather, column, spread, apply.
@group(0) @binding(3) var<storage, read_write> args: array<u32>;

// pres words: 0..=MAX_SLOT the marks, then from FULL the full workgroups of clear, gather and column, (x, y) each;
// spread's and apply's are gather's.
const MAX_SLOT: u32 = 8u;
const FULL: u32 = 16u;
const KERNELS: u32 = 5u;

// cfg.n: the slots in use.
@compute @workgroup_size(64)
fn arm(@builtin(global_invocation_id) id: vec3<u32>) {
    let slot = id.x + 2u;
    if (slot > cfg.n || slot > MAX_SLOT) { return; }
    let on = atomicLoad(&pres[slot]) != 0u;
    atomicStore(&pres[slot], 0u);
    for (var j = 0u; j < KERNELS; j++) {
        let f = FULL + 2u * min(j, 2u) - select(0u, 2u, j >= 3u);
        let o = ((slot - 2u) * KERNELS + j) * 4u;
        args[o] = select(0u, atomicLoad(&pres[f]), on);
        args[o + 1u] = atomicLoad(&pres[f + 1u]);
        args[o + 2u] = 1u;
        args[o + 3u] = 0u;
    }
}
