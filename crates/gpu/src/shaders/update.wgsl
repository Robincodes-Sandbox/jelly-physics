// Apply a potential to faces, and extrapolate velocity into faces without weight.
@group(0) @binding(2) var<storage, read_write> kind: array<u32>;
@group(0) @binding(3) var<storage, read_write> phi: array<f32>;
@group(0) @binding(4) var<storage, read_write> vel: array<f32>;
@group(0) @binding(5) var<storage, read_write> valid: array<u32>;
@group(0) @binding(6) var<storage, read_write> vel2: array<f32>;
@group(0) @binding(7) var<storage, read_write> valid2: array<u32>;
// Each face's weight, the reference density over its own (mix.wgsl).
@group(0) @binding(8) var<storage, read_write> wf: array<f32>;

fn kind_at(i: i32, j: i32) -> u32 {
    if (i < 0 || j < 0 || i >= i32(P.nx) || j >= i32(P.ny)) { return AIR; }
    return kind[u32(j) * P.nx + u32(i)];
}
fn phi_at(k: u32, i: i32, j: i32) -> f32 {
    if (k != MATTER) { return 0.0; }
    return phi[u32(j) * P.nx + u32(i)];
}

// cfg.a: 1 marks the faces valid (velocity), 0 leaves the flags (the displacement field).
@compute @workgroup_size(256)
fn gradient(@builtin(global_invocation_id) id: vec3<u32>) {
    let f = idx(id);
    if (f >= nu() + nv()) { return; }
    // Each invocation owns one face. The displacement starts at zero even on a skipped face,
    // so it needs no separate full-grid clear before the overfill solve.
    if (cfg.a == 0u) { vel[f] = 0.0; }
    var i0: i32; var j0: i32; var i1: i32; var j1: i32;
    if (f < nu()) {
        i1 = i32(f % (P.nx + 1u)); j1 = i32(f / (P.nx + 1u)); i0 = i1 - 1; j0 = j1;
    } else {
        let e = f - nu();
        i1 = i32(e % P.nx); j1 = i32(e / P.nx); i0 = i1; j0 = j1 - 1;
    }
    let a = kind_at(i0, j0); let b = kind_at(i1, j1);
    if (a == SOLID || b == SOLID || (a != MATTER && b != MATTER)) { return; }
    // A face the bearing lock holds (lock.wgsl, its weight negated) keeps its velocity, zero, and is solved.
    if (wf[f] < 0.0) {
        if (cfg.a == 1u) { valid[f] = 1u; }
        return;
    }
    vel[f] -= wf[f] * (phi_at(b, i1, j1) - phi_at(a, i0, j0));
    if (cfg.a == 1u) { valid[f] = 1u; }
}

// One layer: a face without weight takes the mean of its valid neighbours (left, right, below, above). Reads
// vel/valid, writes vel2/valid2.
@compute @workgroup_size(256)
fn extrapolate(@builtin(global_invocation_id) id: vec3<u32>) {
    let f = idx(id);
    if (f >= nu() + nv()) { return; }
    var base = 0u; var w = P.nx + 1u; var hgt = P.ny; var e = f;
    if (f >= nu()) { base = nu(); w = P.nx; hgt = P.ny + 1u; e = f - nu(); }
    if (valid[f] != 0u) { vel2[f] = vel[f]; valid2[f] = 1u; return; }
    let i = e % w; let j = e / w;
    var sum = 0.0; var n = 0u;
    if (i > 0u && valid[f - 1u] != 0u) { sum += vel[f - 1u]; n++; }
    if (i + 1u < w && valid[f + 1u] != 0u) { sum += vel[f + 1u]; n++; }
    if (j > 0u && valid[f - w] != 0u) { sum += vel[f - w]; n++; }
    if (j + 1u < hgt && valid[f + w] != 0u) { sum += vel[f + w]; n++; }
    if (n > 0u) { vel2[f] = sum / f32(n); valid2[f] = 1u; } else { vel2[f] = vel[f]; valid2[f] = 0u; }
}

// Faces with matter on neither side and no terrain: the projection never constrained them, so they keep no
// velocity of their own and extrapolation fills them from the matter, as jp-matter's invalidate_free_faces (ADR
// 0020).
@compute @workgroup_size(256)
fn free(@builtin(global_invocation_id) id: vec3<u32>) {
    let f = idx(id);
    if (f >= nu() + nv()) { return; }
    var a: u32; var b: u32;
    if (f < nu()) {
        let i = i32(f % (P.nx + 1u)); let j = i32(f / (P.nx + 1u));
        a = kind_at(i - 1, j); b = kind_at(i, j);
    } else {
        let e = f - nu();
        let i = i32(e % P.nx); let j = i32(e / P.nx);
        a = kind_at(i, j - 1); b = kind_at(i, j);
    }
    if (a != SOLID && b != SOLID && a != MATTER && b != MATTER) { valid[f] = 0u; }
}
