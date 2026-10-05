// Active tiles of one grid level: those holding any MATTER cell. Per substep, `reset` zeroes the indirect count and
// `mark` runs one workgroup per tile, appends the active ones to `list` and ages `flags` (bit 0 active now, bit 1 the
// substep before). The list's order depends on scheduling, so nothing summed over it may depend on its order: dot
// products key their partials by tile number.
@group(0) @binding(2) var<storage, read_write> kind: array<u32>;
@group(0) @binding(3) var<storage, read_write> flags: array<u32>;
@group(0) @binding(4) var<storage, read_write> list: array<u32>;
@group(0) @binding(5) var<storage, read_write> args: array<atomic<u32>>;

var<workgroup> any_matter: atomic<u32>;

@compute @workgroup_size(1)
fn reset() {
    atomicStore(&args[0], 0u);
    atomicStore(&args[1], 1u);
    atomicStore(&args[2], 1u);
}

// Dispatched as (tiles across, tiles down).
@compute @workgroup_size(256)
fn mark(@builtin(workgroup_id) w: vec3<u32>, @builtin(local_invocation_index) li: u32) {
    let t = w.y * ((cfg.nx + TILE - 1u) / TILE) + w.x;
    let c = tile_cell(t, li, cfg.nx, cfg.ny);
    if (c != NONE && kind[c] == MATTER) { atomicOr(&any_matter, 1u); }
    workgroupBarrier();
    if (li == 0u) {
        let on = atomicLoad(&any_matter);
        flags[t] = ((flags[t] & 1u) << 1u) | on;
        if (on == 1u) { list[atomicAdd(&args[0], 1u)] = t; }
    }
}
