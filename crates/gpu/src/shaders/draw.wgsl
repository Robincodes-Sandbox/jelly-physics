// The live view's picture: the box fitted to the screen, one world pixel drawn as a crisp square. Liquid where the
// smoothed density passes half a particle a pixel; lighter near the surface, foam where it runs fast or thin; fixed
// terrain from the solver's solid pixels.
struct Ctl {
    gw: u32, gh: u32, q: f32, bk: f32,
    bx: f32, by: f32, bvx: f32, bvy: f32,
    br: f32, sw: f32, sh: f32, scale: f32,
    offx: f32, offy: f32, wpx: f32, wpy: f32,
    vref: f32, _a: f32, _b: f32, _c: f32,
}
@group(0) @binding(0) var<storage, read> ctl: Ctl;
@group(0) @binding(1) var<storage, read> dens: array<u32>;
@group(0) @binding(2) var<storage, read> spd: array<u32>;
@group(0) @binding(3) var<storage, read> solid_px: array<u32>;

@vertex
fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    let uv = vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u));
    return vec4<f32>(uv * 2.0 - 1.0, 0.0, 1.0);
}

fn cell(i: i32, j: i32) -> vec2<f32> {
    if (i < 0 || j < 0 || i >= i32(ctl.gw) || j >= i32(ctl.gh)) { return vec2<f32>(0.0); }
    let c = u32(j) * ctl.gw + u32(i);
    return vec2<f32>(f32(dens[c]), f32(spd[c]));
}

// Particles per pixel and summed speed weight at pixel (x, y) of the box, bilinear between field cells.
fn field(x: f32, y: f32) -> vec2<f32> {
    let g = vec2<f32>(x, y) / ctl.q - 0.5;
    let b = floor(g);
    let f = g - b;
    let i = i32(b.x); let j = i32(b.y);
    let a = mix(cell(i, j), cell(i + 1, j), f.x);
    let c = mix(cell(i, j + 1), cell(i + 1, j + 1), f.x);
    return mix(a, c, f.y) / vec2<f32>(256.0 * ctl.q * ctl.q, 1.0);
}

// A wider kernel: four bilinear taps half a cell apart.
fn blur(x: f32, y: f32) -> vec2<f32> {
    let o = 0.5 * ctl.q;
    return 0.25 * (field(x - o, y - o) + field(x + o, y - o) + field(x - o, y + o) + field(x + o, y + o));
}

fn hash(x: i32, y: i32) -> f32 {
    var h = u32(x) * 374761393u + u32(y) * 668265263u;
    h = (h ^ (h >> 13u)) * 1274126177u;
    return f32(h & 1023u) / 1023.0;
}

// Pixels up to the free surface, out to 64: marched in 3-pixel steps from a dithered start with the same test that
// draws a pixel as liquid, the crossing placed between the last two samples. Stops at the first air, so a splash
// above casts nothing on the water beneath it.
fn surface_distance(x: f32, y: f32, jit: f32) -> f32 {
    var last = blur(x, y).x;
    var r = jit;
    for (var k = 0; k < 22; k++) {
        let n = r + 3.0;
        if (y + n >= ctl.wpy) { return n; }
        let f = blur(x, y + n).x;
        if (f < 0.5) { return r + 3.0 * clamp((last - 0.5) / max(last - f, 1e-3), 0.0, 1.0); }
        last = f;
        r = n;
    }
    return 64.0;
}

@fragment
fn fs(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let bg = mix(vec3<f32>(0.010, 0.012, 0.018), vec3<f32>(0.022, 0.026, 0.038), pos.y / ctl.sh);
    let x = (pos.x - ctl.offx) / ctl.scale;
    let y = ctl.wpy - (pos.y - ctl.offy) / ctl.scale;
    if (x < 0.0 || y < 0.0 || x >= ctl.wpx || y >= ctl.wpy) { return vec4<f32>(bg * 0.6, 1.0); }
    let px = i32(x); let py = i32(y);
    if (solid_px[u32(py) * u32(ctl.wpx) + u32(px)] != 0u) {
        let n = hash(px, py);
        return vec4<f32>(vec3<f32>(0.10, 0.095, 0.09) + n * vec3<f32>(0.035, 0.03, 0.025), 1.0);
    }
    let cx = f32(px) + 0.5; let cy = f32(py) + 0.5;
    let f = blur(cx, cy);
    let d = f.x;
    if (d < 0.5) { return vec4<f32>(bg, 1.0); }
    let speed = f.y * 16.0 / max(d * 256.0 * ctl.q * ctl.q, 1.0);
    let depth = 1.0 - exp(-surface_distance(cx, cy, hash(px, py) * 3.0) / 18.0);
    let surface = vec3<f32>(0.20, 0.62, 0.86);
    let deep = vec3<f32>(0.02, 0.10, 0.26);
    var col = mix(surface, deep, depth);
    // Thin bright rim at the free surface, and foam with speed and with aeration.
    col = mix(col, vec3<f32>(0.62, 0.86, 0.97), select(0.0, 0.7, field(cx, cy + 1.0).x < 0.5));
    // Foam where the liquid runs fast for its tank (vref is the speed of a fall through the box's height) and where
    // it is thin with air.
    let foam = clamp((speed / ctl.vref - 0.8) / 0.6, 0.0, 1.0) * 0.6 + clamp((0.7 - d) / 0.2, 0.0, 1.0) * 0.5;
    col = mix(col, vec3<f32>(0.88, 0.95, 1.0), clamp(foam, 0.0, 0.9) * (0.75 + 0.25 * hash(px, py)));
    return vec4<f32>(col, 1.0);
}
