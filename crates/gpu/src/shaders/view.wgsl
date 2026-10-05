// The live view's compute side: particles splatted into a density and speed field over the solver's box, and the
// brush that drags particles toward the pointer's velocity. `draw.wgsl` shades the field.
struct Part { x: vec2<f32>, v: vec2<f32>, cu: vec2<f32>, cv: vec2<f32> }
// gw by gh field cells of q pixels each; the brush at (bx, by) m moving at (bvx, bvy), radius br m, weight bk per
// tick; the rest is the screen mapping, read by draw.wgsl.
struct Ctl {
    gw: u32, gh: u32, q: f32, bk: f32,
    bx: f32, by: f32, bvx: f32, bvy: f32,
    br: f32, sw: f32, sh: f32, scale: f32,
    offx: f32, offy: f32, wpx: f32, wpy: f32,
    vref: f32, _a: f32, _b: f32, _c: f32,
}
@group(0) @binding(2) var<storage, read_write> parts: array<Part>;
@group(0) @binding(3) var<storage, read_write> dens: array<atomic<u32>>;
@group(0) @binding(4) var<storage, read_write> spd: array<atomic<u32>>;
@group(0) @binding(5) var<storage, read_write> ctl: Ctl;

// A particle's weight in the field: one particle is 256, so a field cell at rest holds 256 q^2.
const W: f32 = 256.0;
// Speed in the field, per unit weight: 1/16 m/s.
const SPD: f32 = 16.0;

@compute @workgroup_size(256)
fn clear(@builtin(global_invocation_id) id: vec3<u32>) {
    let c = idx(id);
    if (c >= ctl.gw * ctl.gh) { return; }
    atomicStore(&dens[c], 0u);
    atomicStore(&spd[c], 0u);
}

@compute @workgroup_size(256)
fn splat(@builtin(global_invocation_id) id: vec3<u32>) {
    let k = idx(id);
    if (k >= P.np) { return; }
    let p = parts[k];
    let g = (p.x - vec2<f32>(P.ox, P.oy)) / (P.s * ctl.q) - 0.5;
    let b = floor(g);
    let f = g - b;
    let sp = min(length(p.v), 200.0) * SPD;
    for (var dy = 0; dy < 2; dy++) {
        for (var dx = 0; dx < 2; dx++) {
            let i = i32(b.x) + dx; let j = i32(b.y) + dy;
            if (i < 0 || j < 0 || i >= i32(ctl.gw) || j >= i32(ctl.gh)) { continue; }
            let w = select(1.0 - f.x, f.x, dx == 1) * select(1.0 - f.y, f.y, dy == 1);
            let c = u32(j) * ctl.gw + u32(i);
            atomicAdd(&dens[c], u32(w * W + 0.5));
            atomicAdd(&spd[c], u32(w * sp + 0.5));
        }
    }
}

// Within the radius, velocity moves toward the pointer's by bk times a smooth falloff: a hand in the water.
@compute @workgroup_size(256)
fn brush(@builtin(global_invocation_id) id: vec3<u32>) {
    let k = idx(id);
    if (k >= P.np || ctl.bk <= 0.0) { return; }
    let d = length(parts[k].x - vec2<f32>(ctl.bx, ctl.by)) / ctl.br;
    if (d >= 1.0) { return; }
    let w = ctl.bk * (1.0 - d * d) * (1.0 - d * d);
    parts[k].v = mix(parts[k].v, vec2<f32>(ctl.bvx, ctl.bvy), w);
}
