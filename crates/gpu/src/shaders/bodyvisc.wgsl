// Bodies in the viscous solve (after visc_wall.wgsl). A body is a moving wall to the viscous rows: a solved face
// beside one is pulled towards the body's velocity there, j . X, X = (v, w), and the body is pulled back by the same
// stress. Each link l, a solved face f and a wall face g of body b, carries a = dt s mu pull (the row's k mu pull
// over a face's h^2 s) and j_l = (e, r x e), e f's direction. The body's own row, with M = diag(m, m, I):
//     (M + sum a j j^T) X = M X0 + sum a u_f j,
// solved directly after each colour of each sweep, so the sweeps are block Gauss-Seidel on one symmetric positive
// system: the viscous step stays a dissipation, matter and bodies together. Its impulse M (X - X0) goes into the
// force sums like the pressure's (ADR 0042), so couple.wgsl's kick moves the body and the CPU's rigid step gets it.
//
// The pressure solve sees each solved face stiffened to rho + 4 k mu (ADR 0047); a body beside it is stiffened by the
// same factor here (`stiffen`), so that in one liquid every weight scales alike and the projection's velocities and
// the body's push are what they would be unstiffened.
struct Body {
    com: vec2<f32>, v: vec2<f32>, w: f32, cw: f32, cv: vec2<f32>,
    wm: f32, wi: f32, im: f32, ii: f32, rim: f32, first: u32, count: u32, pad: u32,
    grip: vec4<u32>,
}
struct Entry { cell: u32, turn: u32, jx: f32, jy: f32, jw: f32, slot: u32, p0: u32, p1: u32 }

@group(0) @binding(2) var<storage, read_write> solid: array<u32>;
@group(0) @binding(3) var<storage, read_write> bodies: array<Body>;
@group(0) @binding(4) var<storage, read_write> entries: array<Entry>;
@group(0) @binding(5) var<storage, read_write> fv: array<f32>;
@group(0) @binding(6) var<storage, read_write> vel: array<f32>;
@group(0) @binding(7) var<storage, read_write> count: array<u32>;
// bodies.wgsl's force sums, which couple.wgsl's kick applies.
@group(0) @binding(8) var<storage, read_write> forces: array<i32>;
@group(0) @binding(9) var<storage, read_write> cell: array<i32>;
// Per cell, [relative density of a mixed cell | viscosity over the reference density] (viscosity_mu.wgsl `slip_mu`).
@group(0) @binding(10) var<storage, read_write> slipc: array<f32>;

const FN: f32 = 1024.0;
const ROUNDS: u32 = 16u;

// One row of 256 for the tree sums, reused sum by sum: on Metal a workgroup array of nine rows (9 KB) cost about
// 0.15 ms a dispatch whatever the kernel did with it, one of 256 a few microseconds.
var<workgroup> red: array<f32, 256>;

// The workgroup's sum of v, returned to every invocation. The opening barrier keeps a call from overwriting the
// last call's sum before every invocation has read it.
fn total(li: u32, v: f32) -> f32 {
    workgroupBarrier();
    red[li] = v;
    workgroupBarrier();
    for (var s = 128u; s > 0u; s >>= 1u) {
        if (li < s) { red[li] += red[li + s]; }
        workgroupBarrier();
    }
    return red[0];
}

// Before the body's gravity, each substep while a viscous liquid is in the box: the body's stiffness, the mean over
// its wet entry cells of (rho + 4 k mu) / rho, into `pad` as bits, 0 for 1 (couple.wgsl and bodies.wgsl's force divide
// by it). rho over the reference density is a cell's mass over its particles (viscosity_mu.wgsl).
@compute @workgroup_size(256)
fn stiffen(@builtin(workgroup_id) wid: vec3<u32>, @builtin(local_invocation_index) li: u32) {
    let b = wid.x;
    let first = bodies[b].first; let n = bodies[b].count;
    let k = P.dt / (P.h * P.h);
    var se = 0.0; var sn = 0.0;
    for (var r = 0u; r < ROUNDS; r++) {
        let e = r * 256u + li;
        if (e < n) {
            let c = entries[first + e].cell;
            let m = f32(count[c]) + f32(cell[c]) / FX;
            if (m > 0.0) {
                se += 1.0 + 4.0 * k * slipc[P.ncell + c] * f32(count[c]) / m;
                sn += 1.0;
            }
        }
    }
    let te = total(li, se);
    let tn = total(li, sn);
    if (li == 0u) {
        let s = select(1.0, te / tn, tn > 0.0);
        bodies[b].pad = select(0u, bitcast<u32>(s), s > 1.0);
    }
}

// Before the sweeps: the body's row, its centre and its velocity as the pressure solve left it, twice, and sum a j j^T,
// which holds through the sweeps (mu and the fills are set before them).
@compute @workgroup_size(256)
fn vopen(@builtin(workgroup_id) wid: vec3<u32>, @builtin(local_invocation_index) li: u32) {
    let b = wid.x;
    let o = body_row(b);
    if (li == 0u) { fv[o] = bodies[b].com.x; fv[o + 1u] = bodies[b].com.y; }
    storageBarrier();
    let m = walk(b, li);
    var t = array<f32, 6>(0.0, 0.0, 0.0, 0.0, 0.0, 0.0);
    for (var q = 0u; q < 6u; q++) { t[q] = total(li, m[q]); }
    if (li != 0u) { return; }
    let x = vec3<f32>(bodies[b].v, bodies[b].w);
    for (var q = 0u; q < 3u; q++) { fv[o + 2u + q] = x[q]; fv[o + 5u + q] = x[q]; }
    for (var q = 0u; q < 6u; q++) { fv[o + 8u + q] = t[q]; }
}

fn u_face(i: i32, j: i32) -> u32 { return u32(j) * (P.nx + 1u) + u32(i); }
fn v_face(i: i32, j: i32) -> u32 { return nu() + u32(j) * P.nx + u32(i); }

// A link's share of the body's row: (a j j^T as xx, xy, xw, yy, yw, ww; a u j), or nothing where f is not solved.
fn link(f: u32, g: u32, along: bool, n: i32, b: u32, m: ptr<function, array<f32, 9>>) {
    let mu = fv[f];
    if (mu <= 0.0) { return; }
    let l = lattice(f);
    let base = i32(f) - (l.y * l.z + l.x);
    let a = P.dt * P.s * mu * select(1.0, wall_pull(f, l, base, n), along);
    let j = link_j(f, g, along, b);
    (*m)[0] += a * j.x * j.x; (*m)[1] += a * j.x * j.y; (*m)[2] += a * j.x * j.z;
    (*m)[3] += a * j.y * j.y; (*m)[4] += a * j.y * j.z; (*m)[5] += a * j.z * j.z;
    let au = a * vel[f];
    (*m)[6] += au * j.x; (*m)[7] += au * j.y; (*m)[8] += au * j.z;
}

// The body's links, found from its entry cells, each once: across, the cell's face opposite the wall; along, the
// cell's two faces at right angles, f with its neighbour g a cell into the wall, counted from the higher of f's cells
// where the wall beside it is g's owner and from the lower only where it is not. This invocation's share of
// (sum a j j^T as xx, xy, xw, yy, yw, ww; sum a u j).
fn walk(b: u32, li: u32) -> array<f32, 9> {
    let first = bodies[b].first; let n = bodies[b].count;
    let own = b + 2u;
    var m = array<f32, 9>(0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0);
    var dirs = array<vec2<i32>, 4>(vec2<i32>(1, 0), vec2<i32>(-1, 0), vec2<i32>(0, 1), vec2<i32>(0, -1));
    for (var r = 0u; r < ROUNDS; r++) {
        let e = r * 256u + li;
        if (e >= n) { continue; }
        let c = entries[first + e].cell;
        let i = i32(c % P.nx); let j = i32(c / P.nx);
        for (var q = 0u; q < 4u; q++) {
            let d = dirs[q];
            if (word_at(i + d.x, j + d.y) != own) { continue; }
            if (d.x != 0) {
                link(u_face(i + max(-d.x, 0), j), u_face(i + max(d.x, 0), j), false, 0, b, &m);
                for (var s = 0; s < 2; s++) {
                    let f = v_face(i, j + s); let g = v_face(i + d.x, j + s);
                    if (owner(g) != own || (s == 1 && word_at(i + d.x, j + 1) == own)) { continue; }
                    link(f, g, true, select(1, 0, d.x < 0), b, &m);
                }
            } else {
                link(v_face(i, j + max(-d.y, 0)), v_face(i, j + max(d.y, 0)), false, 0, b, &m);
                for (var s = 0; s < 2; s++) {
                    let f = u_face(i + s, j); let g = u_face(i + s, j + d.y);
                    if (owner(g) != own || (s == 1 && word_at(i + 1, j + d.y) == own)) { continue; }
                    link(f, g, true, select(3, 2, d.y < 0), b, &m);
                }
            }
        }
    }
    return m;
}

// After each colour of a sweep: the body's row against the faces as they stand, solved for X, with vopen's
// sum a j j^T.
@compute @workgroup_size(256)
fn vbody(@builtin(workgroup_id) wid: vec3<u32>, @builtin(local_invocation_index) li: u32) {
    let b = wid.x;
    let m = walk(b, li);
    var t = array<f32, 3>(0.0, 0.0, 0.0);
    for (var q = 0u; q < 3u; q++) { t[q] = total(li, m[6u + q]); }
    if (li != 0u) { return; }
    // (I + W A) X = X0 + W s, W = (1/m, 1/m, 1/I): a fixed body (W = 0) keeps X0. Its determinant is at least 1.
    let o = body_row(b);
    let x0 = vec3<f32>(fv[o + 5u], fv[o + 6u], fv[o + 7u]);
    let w = vec3<f32>(bodies[b].im, bodies[b].im, bodies[b].ii);
    var s6 = array<f32, 6>(0.0, 0.0, 0.0, 0.0, 0.0, 0.0);
    for (var q = 0u; q < 6u; q++) { s6[q] = fv[o + 8u + q]; }
    let a = mat3x3<f32>(vec3<f32>(s6[0], s6[1], s6[2]), vec3<f32>(s6[1], s6[3], s6[4]), vec3<f32>(s6[2], s6[4], s6[5]));
    var k = mat3x3<f32>(vec3<f32>(1.0, 0.0, 0.0), vec3<f32>(0.0, 1.0, 0.0), vec3<f32>(0.0, 0.0, 1.0));
    for (var q = 0u; q < 3u; q++) { k[q] += a[q] * w; }
    let rhs = x0 + w * vec3<f32>(t[0], t[1], t[2]);
    let det = determinant(k);
    var x = x0;
    if (det >= 0.5 && det < 1e30) {
        // Cramer's rule, column by column.
        for (var q = 0u; q < 3u; q++) {
            var kq = k;
            kq[q] = rhs;
            x[q] = determinant(kq) / det;
        }
    }
    fv[o + 2u] = x.x; fv[o + 3u] = x.y; fv[o + 4u] = x.z;
}

// After the sweeps: the viscous impulse, m (X - X0) / dt and I (w - w0) / dt, into the force sums; couple.wgsl's kick
// then moves the body by them.
@compute @workgroup_size(256)
fn vclose(@builtin(workgroup_id) wid: vec3<u32>, @builtin(local_invocation_index) li: u32) {
    let b = wid.x;
    if (li != 0u) { return; }
    let o = body_row(b);
    let dx = vec3<f32>(fv[o + 2u] - fv[o + 5u], fv[o + 3u] - fv[o + 6u], fv[o + 4u] - fv[o + 7u]);
    let im = bodies[b].im; let ii = bodies[b].ii;
    let f = select(vec2<f32>(0.0), dx.xy / (im * P.dt), im > 0.0);
    let t = select(0.0, dx.z / (ii * P.dt), ii > 0.0);
    forces[4u * b] += i32(round(f.x * FN));
    forces[4u * b + 1u] += i32(round(f.y * FN));
    forces[4u * b + 2u] += i32(round(t * FN));
}
