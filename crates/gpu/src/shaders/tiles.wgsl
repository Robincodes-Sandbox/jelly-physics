// Active tiles of one grid level: those holding any MATTER cell. Per substep, `reset` zeroes the count and fills
// `list` with NONE, and `mark` runs one workgroup per tile, appends the active ones to `list` and ages `flags` (bit 0
// active now, bit 1 the substep before). The solve dispatches one workgroup per tile of the level, direct, and the
// workgroups past the count find NONE and do nothing: an indirect dispatch costs ~55 us on Dawn's D3D12 backend
// whatever its size, and the solve issues ~1100 a frame (docs/learnings/windows-d3d12.md). The list's order depends on scheduling, so nothing summed over it may depend on its order: dot
// products key their partials by tile number.
@group(0) @binding(2) var<storage, read_write> kind: array<u32>;
@group(0) @binding(3) var<storage, read_write> flags: array<u32>;
@group(0) @binding(4) var<storage, read_write> list: array<u32>;
@group(0) @binding(5) var<storage, read_write> args: array<atomic<u32>>;
@group(0) @binding(6) var<storage, read_write> coef: array<vec4<f32>>;
// The fine level's face weights (mix.wgsl); coarser levels bind it and never read it.
@group(0) @binding(7) var<storage, read_write> wf: array<f32>;
@group(0) @binding(8) var<storage, read_write> solid: array<u32>;

var<workgroup> any_matter: atomic<u32>;

@compute @workgroup_size(256)
fn reset(@builtin(local_invocation_index) li: u32) {
    let n = ((cfg.nx + TILE - 1u) / TILE) * ((cfg.ny + TILE - 1u) / TILE);
    for (var t = li; t < n; t += 256u) { list[t] = NONE; }
    if (li == 0u) {
        atomicStore(&args[0], 0u);
        atomicStore(&args[1], 1u);
        atomicStore(&args[2], 1u);
    }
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

// The fine level's coefficients from its cell kinds and face weights (multigrid's `coef`): diag = the weights of the
// faces to non-solid neighbours plus `anchor` per solid one, minus the weight to each MATTER neighbour on the right
// and above. Over every cell. The anchor keeps a pocket of matter with no air to fix its level, closed in by
// sleeping cells or by terrain (a round's crater; ADR 0060 and its revision), from making the operator singular: CG
// then stepped without bound along its constant. A face the bearing lock holds (lock.wgsl) has its weight negated and
// counts as one to a solid cell.
@compute @workgroup_size(256)
fn coefs(@builtin(global_invocation_id) id: vec3<u32>) {
    let c = idx(id);
    if (c >= cfg.nx * cfg.ny) { return; }
    if (kind[c] != MATTER) { coef[c] = vec4<f32>(0.0); return; }
    let i = c % cfg.nx; let j = c / cfg.nx;
    let fu = j * (cfg.nx + 1u) + i;
    let fv = (cfg.nx + 1u) * cfg.ny + j * cfg.nx + i;
    var w = array<f32, 4>(wf[fu + 1u], wf[fu], wf[fv + cfg.nx], wf[fv]);
    var d = 0.0;
    let nb = array<vec2<i32>, 4>(vec2(i32(i) + 1, i32(j)), vec2(i32(i) - 1, i32(j)), vec2(i32(i), i32(j) + 1), vec2(i32(i), i32(j) - 1));
    var k = array<u32, 4>(AIR, AIR, AIR, AIR);
    for (var q = 0u; q < 4u; q++) {
        let p = nb[q];
        var other = c;
        if (p.x >= 0 && p.y >= 0 && p.x < i32(cfg.nx) && p.y < i32(cfg.ny)) {
            other = u32(p.y) * cfg.nx + u32(p.x);
            k[q] = kind[other];
        }
        let base = cfg.nx * cfg.ny;
        if ((solid[base + c] | solid[base + other]) != 0u) { w[q] *= 0.5; }
        d += select(w[q], P.anchor, k[q] == SOLID || w[q] < 0.0);
    }
    coef[c] = vec4<f32>(d, select(0.0, -w[0], k[0] == MATTER && w[0] > 0.0), select(0.0, -w[2], k[2] == MATTER && w[2] > 0.0), 1.0);
}
