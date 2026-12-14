// The bearing lock (`matter.bearing_lock`, docs/plans/bearing-rethink.md): grains under a footing that carries less
// than the sand's bearing capacity are rigid. Each substep, from the last substep's `column` (friction.wgsl), a
// footing is a run of columns whose topmost grain cell carries a body's weight; its width B, its mean load q, the
// grains' unit weight gamma, friction phi and cohesion c at its base, and its embedment D below the surface beside it
// give Terzaghi's strip capacity q_ult = c Nc + gamma D Nq + gamma B Ngamma / 2 (Vesic's Ngamma). Where q <= q_ult the
// footing's marked cells lock: every face between a locked cell and an unlocked one, solids aside, is held at zero
// velocity and leaves the projection (its weight negated, which `coefs` and `gradient` read as a solid face). The
// locked block is then a pocket walled in by the held faces, the body and the ground, its faces inside still in the
// projection, so its pressure stays connected and carries the body's weight to the ground in the coupled solve
// (ADR 0042), as terrain would. Holding every face of a locked cell instead left each cell an island on the anchor
// alone, and the solve threw the toy tank metres. A cell with a face faster than FREE before the projection never
// locks. With no body nothing is marked and nothing changes.
@group(0) @binding(2) var<storage, read_write> kind: array<u32>;
@group(0) @binding(3) var<storage, read_write> fr: array<f32>;
@group(0) @binding(4) var<storage, read_write> vel: array<f32>;
@group(0) @binding(5) var<storage, read_write> wf: array<f32>;
// [per column: footing row (-1 none) | its load q, Pa | the row of its topmost matter cell (-1 none) | per column 1
// where its footing holds, else 0 | per cell 1 where locked, else 0].
@group(0) @binding(6) var<storage, read_write> lk: array<f32>;

// Loose beds release at 0.5 m/s. Cohesion can raise this up to 2 m/s, below a fast impact.
const FREE: f32 = 0.5;

fn nn() -> u32 { return (P.nx + 1u) * (P.ny + 1u); }
fn law_at() -> u32 { return 3u * P.ncell + nn() + nu() + nv(); }
fn load_at() -> u32 { return law_at() + 4u * P.ncell + 5u * nn(); }
fn marked(c: u32) -> bool { return kind[c] == MATTER && fr[load_at() + P.ncell + c] > 0.0; }
fn foot_row(i: i32) -> f32 { return lk[u32(i)]; }
fn top_row(i: i32) -> f32 { return lk[2u * P.nx + u32(i)]; }

// Per column: the footing, the topmost marked grain cell, and the load on it, the weight above its top (above its
// centre less half its own grains, which `column` has in full by its bottom); and the topmost matter cell, for the
// embedment of a footing beside it.
@compute @workgroup_size(256)
fn foot(@builtin(global_invocation_id) id: vec3<u32>) {
    let i = idx(id);
    if (i >= P.nx) { return; }
    var t = -1; var top = -1;
    for (var k = 0u; k < 8192u; k++) {
        if (k >= P.ny) { break; }
        let j = i32(P.ny - k - 1u);
        let c = u32(j) * P.nx + i;
        if (top < 0 && kind[c] == MATTER) { top = j; }
        if (marked(c)) { t = j; break; }
    }
    var q = 0.0;
    if (t >= 0) {
        let c = u32(t) * P.nx + i;
        let w = fr[law_at() + 4u * c + 3u];
        q = max(2.0 * w - fr[c], 0.0);
    }
    lk[i] = f32(t);
    lk[P.nx + i] = q;
    lk[2u * P.nx + i] = f32(top);
}

// Per column with a footing: the run of footing columns it is in, and whether the run's mean load is within its
// capacity at this column's base.
@compute @workgroup_size(256)
fn gate(@builtin(global_invocation_id) id: vec3<u32>) {
    let i = i32(idx(id));
    if (i >= i32(P.nx)) { return; }
    var hold = 0.0;
    let t = foot_row(i);
    if (t >= 0.0) {
        var a = i; var b = i;
        for (var s = 0; s < 512 && a > 0 && foot_row(a - 1) >= 0.0; s++) { a--; }
        for (var s = 0; s < 512 && b + 1 < i32(P.nx) && foot_row(b + 1) >= 0.0; s++) { b++; }
        var q = 0.0; var base = -1.0;
        for (var s = 0; s < 1025 && s <= b - a; s++) { q += lk[P.nx + u32(a + s)]; base = max(base, foot_row(a + s)); }
        q /= f32(b - a + 1);
        var beside = 1e9;
        if (a > 0) { beside = min(beside, top_row(a - 1)); }
        if (b + 1 < i32(P.nx)) { beside = min(beside, top_row(b + 1)); }
        let d = select(0.0, max(beside - base, 0.0) * P.h, beside < 1e8);
        let c = u32(t) * P.nx + u32(i);
        let l = vec4<f32>(fr[law_at() + 4u * c], fr[law_at() + 4u * c + 1u], fr[law_at() + 4u * c + 2u], fr[law_at() + 4u * c + 3u]);
        let gamma = max(2.0 * (fr[c] - l.w) / P.h, 0.0);
        let sp = clamp(l.x, 0.0, 0.95);
        let cp = sqrt(1.0 - sp * sp);
        let tp = sp / cp;
        let k = tan(0.7853982 + 0.5 * asin(sp));
        let nq = exp(3.1415927 * tp) * k * k;
        let ng = 2.0 * (nq + 1.0) * tp;
        let nc = select(5.14, (nq - 1.0) / max(tp, 1e-6), tp > 1e-3);
        let coh = l.y / cp;
        let ult = coh * nc + gamma * d * nq + 0.5 * gamma * f32(b - a + 1) * P.h * ng;
        hold = select(0.0, 1.0, q <= ult);
    }
    lk[3u * P.nx + u32(i)] = hold;
}



// Per cell: locked where marked, in a column whose footing holds, and slow on all four faces.
@compute @workgroup_size(256)
fn cells(@builtin(global_invocation_id) id: vec3<u32>) {
    let c = idx(id);
    if (c >= P.ncell) { return; }
    let i = c % P.nx; let j = c / P.nx;
    var on = marked(c) && lk[3u * P.nx + i] > 0.0;
    if (on) {
        let fu = j * (P.nx + 1u) + i;
        let fv = nu() + j * P.nx + i;
        // Cohesive beds withstand dynamic pressure up to their shear strength.
        // Estimate density from the cell's own half-weight. A fast stream over
        // unloaded or nearly empty cells must never make an immovable footing.
        let row = law_at() + 4u * c;
        let coh_cos = max(fr[row + 1u], 0.0);
        let rho = max(2.0 * (fr[c] - fr[row + 3u]) / max(P.h * P.g, 1e-6), 1.0);
        let limit = clamp(sqrt(2.0 * coh_cos / rho), FREE, 2.0);
        let peak = max(max(abs(vel[fu]), abs(vel[fu + 1u])), max(abs(vel[fv]), abs(vel[fv + P.nx])));
        on = peak <= limit;
    }
    lk[4u * P.nx + c] = select(0.0, 1.0, on);
}

fn locked(i: i32, j: i32) -> bool {
    if (i < 0 || j < 0 || i >= i32(P.nx) || j >= i32(P.ny)) { return false; }
    return lk[4u * P.nx + u32(j) * P.nx + u32(i)] > 0.0;
}
fn solid_at(i: i32, j: i32) -> bool {
    if (i < 0 || j < 0 || i >= i32(P.nx) || j >= i32(P.ny)) { return false; }
    return kind[u32(j) * P.nx + u32(i)] == SOLID;
}

// Per face with a locked cell on one side only and no solid on either: its velocity to zero, and by cfg.a its weight
// out of the projection (0, negated), back in (1, made positive again before the viscosity and friction read it), or
// left as it is (2, after the friction, which moved it).
@compute @workgroup_size(256)
fn hold(@builtin(global_invocation_id) id: vec3<u32>) {
    let f = idx(id);
    if (f >= nu() + nv()) { return; }
    var i0: i32; var j0: i32; var i1: i32; var j1: i32;
    if (f < nu()) {
        i1 = i32(f % (P.nx + 1u)); j1 = i32(f / (P.nx + 1u)); i0 = i1 - 1; j0 = j1;
    } else {
        let e = f - nu();
        i1 = i32(e % P.nx); j1 = i32(e / P.nx); i0 = i1; j0 = j1 - 1;
    }
    if (locked(i0, j0) == locked(i1, j1) || solid_at(i0, j0) || solid_at(i1, j1)) { return; }
    vel[f] = 0.0;
    if (cfg.a == 0u) { wf[f] = -abs(wf[f]); }
    if (cfg.a == 1u) { wf[f] = abs(wf[f]); }
}
