// Classify cells, turn the scatter into face velocities, and build both right-hand sides.
@group(0) @binding(2) var<storage, read_write> count: array<u32>;
@group(0) @binding(3) var<storage, read_write> solid: array<u32>;
@group(0) @binding(4) var<storage, read_write> kind: array<u32>;
@group(0) @binding(5) var<storage, read_write> acc: array<i32>;
@group(0) @binding(6) var<storage, read_write> vel: array<f32>;
@group(0) @binding(7) var<storage, read_write> valid: array<u32>;
@group(0) @binding(8) var<storage, read_write> b1: array<f32>;
@group(0) @binding(9) var<storage, read_write> b2: array<f32>;
// Cells held at rest by sleep (sleep.wgsl): solid to the grid, as the terrain's.
@group(0) @binding(10) var<storage, read_write> rest: array<u32>;
// The pour's volume source (pour.wgsl): placed this tick at [0, ncell), placed into a full cell at [ncell, 2 ncell).
@group(0) @binding(11) var<storage, read_write> src: array<u32>;

fn kind_at(i: i32, j: i32) -> u32 {
    if (i < 0 || j < 0 || i >= i32(P.nx) || j >= i32(P.ny)) { return AIR; }
    return kind[u32(j) * P.nx + u32(i)];
}

fn capacity(c: u32) -> f32 {
    return select(1.0, 0.5, solid[P.ncell + c] != 0u);
}
// Four uncompressed pixels per full-depth cell (ADR 0102).
fn occupancy(c: u32) -> f32 { return (f32(count[c]) - f32(acc[3u * (nu() + nv()) + c]) / FX) * 0.25; }
// An enclosed cell this little under full is left alone (project.rs `DEADBAND`): only compaction makes such a cell.
const DEADBAND: f32 = 0.05;

// A cell is MATTER at `fill` of its rest volume.
@compute @workgroup_size(256)
fn classify(@builtin(global_invocation_id) id: vec3<u32>) {
    let c = idx(id);
    if (c >= P.ncell) { return; }
    var k = AIR;
    if (solid[c] != 0u || rest[c] != 0u) { k = SOLID; } else if (occupancy(c) >= P.fill * capacity(c)) { k = MATTER; }
    // With two samples per cell a submerged section often has no centre
    // in a cell even though neighbouring splats cover all four faces.
    // Reconstruct that isolated missing sample from the same scatter as
    // the face velocities. Its occupancy stays zero for volume transport.
    if (k == AIR && solid[P.ncell + c] != 0u) {
        let i = c % P.nx; let j = c / P.nx;
        if (i > 0u && j > 0u && i + 1u < P.nx && j + 1u < P.ny &&
            min(min(count[c-1u],count[c+1u]),min(count[c-P.nx],count[c+P.nx])) != 0u &&
            min(min(count[c-P.nx-1u],count[c-P.nx+1u]),min(count[c+P.nx-1u],count[c+P.nx+1u])) != 0u) {
            let u = j * (P.nx + 1u) + i;
            let v = 2u * nu() + c;
            if (min(min(acc[u],acc[u+1u]),min(acc[v],acc[v+P.nx])) > 0) { k = MATTER; }
        }
    }
    kind[c] = k;
}

// The scatter as face velocities, mass-weighted as jp-matter's, before any force: FLIP's old field is copied from this (as the CPU's is), so its
// increment carries gravity and the solid boundary whole.
@compute @workgroup_size(256)
fn faces(@builtin(global_invocation_id) id: vec3<u32>) {
    let f = idx(id);
    if (f >= nu() + nv()) { return; }
    let nf = nu() + nv();
    var w: i32; var m: i32; var d: i32;
    if (f < nu()) {
        w = acc[f]; m = acc[nu() + f]; d = acc[2u * nf + f];
    } else {
        let e = f - nu();
        w = acc[2u * nu() + e]; m = acc[2u * nu() + nv() + e]; d = acc[2u * nf + nu() + e];
    }
    // Momentum over mass: the weight by volume plus the density excess (p2g.wgsl).
    let wm = w + d;
    vel[f] = select(0.0, f32(m) / f32(wm), w > 0 && wm > 0);
    valid[f] = select(0u, 1u, w > 0);
}

// Then the forces: faces on a solid boundary hold the solid's velocity (zero); gravity acts on faces with particle
// weight.
@compute @workgroup_size(256)
fn forces(@builtin(global_invocation_id) id: vec3<u32>) {
    let f = idx(id);
    if (f >= nu() + nv()) { return; }
    var a: u32; var b: u32; var g = 0.0;
    if (f < nu()) {
        let i = i32(f % (P.nx + 1u)); let j = i32(f / (P.nx + 1u));
        a = kind_at(i - 1, j); b = kind_at(i, j);
    } else {
        let e = f - nu();
        let i = i32(e % P.nx); let j = i32(e / P.nx);
        a = kind_at(i, j - 1); b = kind_at(i, j);
        g = grav(u32(j)) * P.dt;
    }
    var ok = valid[f] != 0u;
    var val = 0.0;
    if (ok) { val = vel[f] - g; }
    if (a == SOLID || b == SOLID) { val = 0.0; ok = (a == SOLID) != (b == SOLID); }
    vel[f] = val;
    valid[f] = select(0u, 1u, ok);
}

// The pressure solves in potential form: u -= w (phi_r - phi_l), w the face weight (mix.wgsl). b1 removes divergence; b2 corrects `corr` of each
// cell's overfill this substep, and of its underfill when no neighbour is air (ADR 0012), as a displacement that
// moves particles and never enters their velocity. Matter the pour placed into a full cell this tick is a source in b1
// (ADR 0061): the water there makes room for it at the rate it came, over the tick's substeps, as a real flow, for as
// long as the cell is still over full: matter that flies on out of it needs no room made.
@compute @workgroup_size(256)
fn rhs(@builtin(global_invocation_id) id: vec3<u32>) {
    let c = idx(id);
    if (c >= P.ncell) { return; }
    if (kind[c] != MATTER) { b1[c] = 0.0; b2[c] = 0.0; return; }
    let i = c % P.nx; let j = c / P.nx;
    let fu = j * (P.nx + 1u) + i;
    let fv = nu() + j * P.nx + i;
    let occ = occupancy(c);
    // Flux through the narrower section. The same aperture multiplies the
    // matrix entry in tiles.wgsl, never the velocity update itself.
    let vol = capacity(c);
    let r = min(vol, capacity(select(c, c + 1u, i + 1u < P.nx)));
    let l = min(vol, capacity(select(c, c - 1u, i > 0u)));
    let t = min(vol, capacity(select(c, c + P.nx, j + 1u < P.ny)));
    let a = min(vol, capacity(select(c, c - P.nx, j > 0u)));
    var b = -(r * vel[fu + 1u] - l * vel[fu] + t * vel[fv + P.nx] - a * vel[fv]);
    if (P.pour_sub > 0u) { b += min(f32(src[P.ncell + c]) * 0.25, max(occ - vol, 0.0)) * P.h / (f32(P.pour_sub) * P.dt); }
    b1[c] = b;
    let ii = i32(i); let jj = i32(j);
    let enclosed = kind_at(ii - 1, jj) != AIR && kind_at(ii + 1, jj) != AIR && kind_at(ii, jj - 1) != AIR && kind_at(ii, jj + 1) != AIR;
    b2[c] = select(0.0, P.corr * (occ - vol) * P.h / P.dt, occ > vol || (enclosed && occ <= vol - DEADBAND));
}
