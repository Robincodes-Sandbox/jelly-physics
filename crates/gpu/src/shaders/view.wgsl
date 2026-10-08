// The live view's compute side: the picture by the CPU renderer's rules (`jp_render::render`) over a rectangle of
// world pixels, and the brush that drags particles toward the pointer's velocity. `draw.wgsl` scales the picture to
// the screen.
struct Part { x: vec2<f32>, v: vec2<f32>, cu: vec2<f32>, cv: vec2<f32>, m: u32, d: f32 }
// The view: vw by vh world pixels from (vx0, vy0); the brush at (bx, by) m moving at (bvx, bvy), radius br m, weight
// bk per tick; the screen mapping; the box's size in pixels; the speed cap; the surface threshold; the ramps' length;
// the material slots; the grains, a bit per material id; what the picture shows, 1 for temperature (ADR 0048).
struct Ctl {
    vw: u32, vh: u32, vx0: i32, vy0: i32,
    bk: f32, bx: f32, by: f32, bvx: f32,
    bvy: f32, br: f32, sw: f32, sh: f32,
    scale: f32, offx: f32, offy: f32, wpx: f32,
    wpy: f32, vref: f32, thr: f32, nramp: u32,
    nmat: u32, gmask: u32, mode: u32, _pad: u32,
}
@group(0) @binding(2) var<storage, read_write> parts: array<Part>;
@group(0) @binding(3) var<storage, read_write> dens: array<atomic<u32>>;
// Per pixel: LIQUID when the smoothed density passes the threshold.
@group(0) @binding(4) var<storage, read_write> flags: array<atomic<u32>>;
@group(0) @binding(5) var<storage, read_write> img: array<u32>;
// The background, a drop per material, a ramp by depth per material (nramp each), a grain colour per material and
// seed (256 each), then the terrain over the view, zero where there is none.
@group(0) @binding(6) var<storage, read_write> look: array<u32>;
@group(0) @binding(7) var<storage, read_write> ctl: Ctl;
// Per pixel, [the last liquid particle to splat on it | the last drop in it], as (index + 1) << 5 | material, then
// [the last grain in it] as index + 1: the CPU renderer goes through particles in order and the last one wins, which
// the highest index is.
@group(0) @binding(8) var<storage, read_write> tag: array<atomic<u32>>;
// The particles' enthalpy and heat.wgsl's materials, 16 words a row (`Mat`): for the temperature view.
struct State { h: f32, w: u32 }
@group(0) @binding(9) var<storage, read_write> state: array<State>;
@group(0) @binding(10) var<storage, read_write> heat: array<f32>;

const LIQUID: u32 = 2u;

// A particle's material and colour seed (taken.rs `word`).
fn mat(p: Part) -> u32 { return p.m & 0xffffu; }
fn grain(m: u32) -> bool { return m < 32u && ((ctl.gmask >> m) & 1u) != 0u; }
fn tagged(k: u32, m: u32) -> u32 { return ((k + 1u) << 5u) | min(m, 31u); }
fn slot(m: u32) -> u32 { return min(m, ctl.nmat - 1u); }
fn grains() -> u32 { return 1u + ctl.nmat * (1u + ctl.nramp); }
fn terrain(c: u32) -> u32 { return look[grains() + ctl.nmat * 256u + c]; }

fn npix() -> u32 { return ctl.vw * ctl.vh; }

// A particle in view pixels, as the CPU computes it from its snapshot.
fn at(p: Part) -> vec2<f32> {
    return vec2<f32>(p.x.x / P.s - f32(ctl.vx0), p.x.y / P.s - f32(ctl.vy0));
}

@compute @workgroup_size(256)
fn clear(@builtin(global_invocation_id) id: vec3<u32>) {
    let c = idx(id);
    if (c >= npix()) { return; }
    atomicStore(&dens[c], 0u);
    atomicStore(&flags[c], 0u);
    atomicStore(&tag[c], 0u);
    atomicStore(&tag[npix() + c], 0u);
    atomicStore(&tag[2u * npix() + c], 0u);
}

@compute @workgroup_size(256)
fn splat(@builtin(global_invocation_id) id: vec3<u32>) {
    let k = idx(id);
    if (k >= P.np) { return; }
    let p = parts[k];
    if (grain(mat(p))) { return; }
    let g = at(p) - 0.5;
    let b = floor(g);
    let f = g - b;
    for (var dy = 0; dy < 2; dy++) {
        for (var dx = 0; dx < 2; dx++) {
            let i = i32(b.x) + dx; let j = i32(b.y) + dy;
            if (i < 0 || j < 0 || i >= i32(ctl.vw) || j >= i32(ctl.vh)) { continue; }
            let w = select(1.0 - f.x, f.x, dx == 1) * select(1.0 - f.y, f.y, dy == 1);
            let c = u32(j) * ctl.vw + u32(i);
            atomicAdd(&dens[c], u32(w * FX + 0.5));
            atomicMax(&tag[c], tagged(k, mat(p)));
        }
    }
}

// The 3 by 3 box sum over nine, against the threshold.
@compute @workgroup_size(256)
fn boxsum(@builtin(global_invocation_id) id: vec3<u32>) {
    let c = idx(id);
    if (c >= npix()) { return; }
    let x = i32(c % ctl.vw); let y = i32(c / ctl.vw);
    var s = 0u;
    for (var dy = -1; dy <= 1; dy++) {
        for (var dx = -1; dx <= 1; dx++) {
            let a = x + dx; let b = y + dy;
            if (a < 0 || b < 0 || a >= i32(ctl.vw) || b >= i32(ctl.vh)) { continue; }
            s += atomicLoad(&dens[u32(b) * ctl.vw + u32(a)]);
        }
    }
    if (f32(s) >= ctl.thr * 9.0 * FX) { atomicOr(&flags[c], LIQUID); }
}

// Each column from the top: depth counts liquid pixels from the surface and restarts at a gap, and the material is
// the last splat's, carried down to pixels no particle reached; nothing is drawn above the column's first. A body's
// pixel (alpha 0xfe, look.rs) counts as depth, so water under a floating body shades as deep as it lies; fixed ground
// restarts it, as the CPU renderer does. The terrain goes over the top.
@compute @workgroup_size(256)
fn column(@builtin(global_invocation_id) id: vec3<u32>) {
    let x = idx(id);
    if (x >= ctl.vw) { return; }
    let bg = look[0];
    var depth = 0u;
    var mat = 0u;
    for (var y = i32(ctl.vh) - 1; y >= 0; y--) {
        let c = u32(y) * ctl.vw + x;
        var col = bg;
        let t = terrain(c);
        if ((t >> 24u) == 0xfeu) {
            depth += 1u;
        } else if ((atomicLoad(&flags[c]) & LIQUID) == 0u) {
            depth = 0u;
        } else {
            let k = atomicLoad(&tag[c]);
            if (k != 0u) { mat = k & 31u; }
            if (mat != 0u) {
                col = look[1u + ctl.nmat + slot(mat) * ctl.nramp + min(depth, ctl.nramp - 1u)];
                depth += 1u;
            }
        }
        img[c] = select(col, t, t != 0u);
    }
}

// A liquid particle in a pixel outside the surface is a drop, unless terrain covers it; a grain is a pixel wherever
// terrain does not cover it. The last of each in the pixel is drawn.
@compute @workgroup_size(256)
fn spray(@builtin(global_invocation_id) id: vec3<u32>) {
    let k = idx(id);
    if (k >= P.np) { return; }
    let p = parts[k];
    let f = floor(at(p));
    if (f.x < 0.0 || f.y < 0.0 || f.x >= f32(ctl.vw) || f.y >= f32(ctl.vh)) { return; }
    let c = u32(f.y) * ctl.vw + u32(f.x);
    if (terrain(c) != 0u) { return; }
    if (grain(mat(p))) {
        atomicMax(&tag[2u * npix() + c], k + 1u);
        return;
    }
    if ((atomicLoad(&flags[c]) & LIQUID) != 0u) { return; }
    atomicMax(&tag[npix() + c], tagged(k, mat(p)));
}

@compute @workgroup_size(256)
fn drops(@builtin(global_invocation_id) id: vec3<u32>) {
    let c = idx(id);
    if (c >= npix()) { return; }
    let t = atomicLoad(&tag[npix() + c]);
    if (t != 0u) { img[c] = look[1u + slot(t & 31u)]; }
    // Grains after drops, as the CPU draws them.
    let g = atomicLoad(&tag[2u * npix() + c]);
    if (g != 0u) {
        let m = parts[g - 1u].m;
        img[c] = look[grains() + slot(m & 0xffffu) * 256u + ((m >> 16u) & 255u)];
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

// The temperature view, from 20 C: cold blue, ambient grey, then yellow, orange, red and white hot at 1200 C. Hot
// steps are on the square root so a warm bath and lava both read.
fn thermal_colour(t: f32) -> vec3<f32> {
    if (t < 0.0) {
        let a = clamp(-t / 70.0, 0.0, 1.0);
        return mix(vec3<f32>(0.45, 0.47, 0.5), vec3<f32>(0.1, 0.25, 0.95), sqrt(a));
    }
    let a = sqrt(clamp(t / 1180.0, 0.0, 1.0));
    let stops = array<vec3<f32>, 5>(
        vec3<f32>(0.45, 0.47, 0.5), vec3<f32>(0.9, 0.8, 0.2), vec3<f32>(0.95, 0.45, 0.1), vec3<f32>(0.85, 0.1, 0.05),
        vec3<f32>(1.0, 0.95, 0.85));
    let x = a * 4.0;
    let i = min(u32(x), 3u);
    return mix(stops[i], stops[i + 1u], x - f32(i));
}

// The particle drawn on pixel c, as the tags hold it: a grain, a drop, or the liquid under the surface; else none.
fn drawn(c: u32) -> u32 {
    let g = atomicLoad(&tag[2u * npix() + c]);
    if (g != 0u) { return g; }
    let d = atomicLoad(&tag[npix() + c]);
    if (d != 0u) { return d >> 5u; }
    if ((atomicLoad(&flags[c]) & LIQUID) == 0u) { return 0u; }
    return atomicLoad(&tag[c]) >> 5u;
}

// In the temperature view, matter takes its temperature's colour over a fifth of its own; terrain stays as it is.
@compute @workgroup_size(256)
fn thermal(@builtin(global_invocation_id) id: vec3<u32>) {
    let c = idx(id);
    if (c >= npix() || ctl.mode != 1u || terrain(c) != 0u) { return; }
    let k = drawn(c);
    if (k == 0u || k > P.np) { return; }
    let m = 16u * clamp(parts[k - 1u].m & 0xffffu, 1u, arrayLength(&heat) / 16u - 1u);
    // heat.wgsl's `temp`: c, then the melting point and the plateau's ends.
    let h = state[k - 1u].h;
    let t = heat[m + 5u] + (h - clamp(h, heat[m + 6u], heat[m + 7u])) / heat[m + 1u];
    let own = vec3<f32>(f32(img[c] & 255u), f32((img[c] >> 8u) & 255u), f32((img[c] >> 16u) & 255u)) / 255.0;
    let o = mix(own, thermal_colour(t), 0.8);
    let b = vec3<u32>(round(clamp(o, vec3<f32>(0.0), vec3<f32>(1.0)) * 255.0));
    img[c] = (img[c] & 0xff000000u) | b.x | (b.y << 8u) | (b.z << 16u);
}
