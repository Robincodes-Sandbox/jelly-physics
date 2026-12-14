// Fire and smoke pixels drawn over the picture (ADR 0074), after the air: each slot of gas.wgsl writes its own pixel.
// Fire goes from a pale yellow core through orange to a dull red as it ages, each pixel's brightness flickering with
// its noise; smoke is a grey that fades out over its life; sparks glow and cool (ADR 0083). Over a page's backdrop (`clear`) both are premultiplied
// like airview.wgsl's smoke, so the air stays see-through around them. Look numbers throughout.
struct Gas { x: vec2<f32>, v: vec2<f32>, age: f32, life: f32, kind: u32, seed: u32 }
@group(0) @binding(2) var<storage, read_write> img: array<u32>;
@group(0) @binding(3) var<storage, read_write> ctl: Ctl;
@group(0) @binding(4) var<storage, read_write> gas: array<Gas>;
// The view's density buffer, for the emission past the picture's white (emit.wgsl, pixel-game-4#195).
@group(0) @binding(5) var<storage, read_write> dens: array<atomic<u32>>;

// A flame's core and a spark at their birth over white: look numbers, fading with age to nothing at the red tips.
const FLAME_GAIN: f32 = 1.6;
const SPARK_GAIN: f32 = 2.4;
// Added, not mixed: two slots on one pixel may race and drop one's share, which only dims it a frame.
fn emit_add(c: u32, e: vec3<f32>) { let a = emit_at() + c; atomicStore(&dens[a], pack9e5(unpack9e5(atomicLoad(&dens[a])) + e)); }

// Before transport, sum the energy of live flame and spark slots into the third tile plane.
@compute @workgroup_size(256)
fn fire_light(@builtin(global_invocation_id) id: vec3<u32>) {
    let k = idx(id);
    if (k >= arrayLength(&gas) || ctl.mode != 0u || ctl.light == 0u) { return; }
    let g = gas[k];
    if (g.kind != 1u && g.kind != 3u) { return; }
    let p = vec2<i32>(floor(g.x / P.s)) - vec2<i32>(ctl.vx0, ctl.vy0);
    if (any(p < vec2<i32>(0)) || p.x >= i32(ctl.vw) || p.y >= i32(ctl.vh)) { return; }
    let n = (vec2<u32>(ctl.vw, ctl.vh) + 7u) / 8u;
    let i = u32(p.y) / 8u * n.x + u32(p.x) / 8u;
    let life = 1.0 - clamp(g.age / max(g.life, 1e-3), 0.0, 1.0);
    atomicAdd(&dens[2u * n.x * n.y + i], u32(life * select(1300.0, 4700.0, g.kind == 1u)));
}

@compute @workgroup_size(256)
fn gas_draw(@builtin(global_invocation_id) id: vec3<u32>) {
    let k = idx(id);
    if (k >= arrayLength(&gas)) { return; }
    let g = gas[k];
    if (g.kind == 0u) { return; }
    let p = vec2<i32>(floor(g.x / P.s)) - vec2<i32>(ctl.vx0, ctl.vy0);
    if (p.x < 0 || p.y < 0 || p.x >= i32(ctl.vw) || p.y >= i32(ctl.vh)) { return; }
    let c = u32(p.y) * ctl.vw + u32(p.x);
    let f = clamp(g.age / max(g.life, 1e-3), 0.0, 1.0);
    let flick = 0.8 + 0.2 * f32(g.seed >> 24u) / 255.0;
    var col: vec3<f32>;
    var a: f32;
    if (g.kind == 1u) {
        // A flame's colour by its age (ADR 0083): a pale core, yellow, orange, then red tips going thin, so a tongue is
        // white-yellow at its root and red where it breaks up. A tenth of the pixels start blue for their first
        // twentieth of a second, the blue at a flame's base where the gas meets the air.
        let stops = array<vec3<f32>, 5>(vec3<f32>(1.0, 0.97, 0.78), vec3<f32>(1.0, 0.82, 0.32), vec3<f32>(1.0, 0.52, 0.1),
            vec3<f32>(0.86, 0.24, 0.05), vec3<f32>(0.5, 0.1, 0.04));
        let x = min(f * 4.0, 3.999);
        let i = u32(x);
        col = mix(stops[i], stops[i + 1u], x - f32(i)) * flick;
        a = 1.0 - 0.65 * f * f;
        if (g.age < 0.05 && (g.seed & 0xf00u) < 0x180u) { col = vec3<f32>(0.42, 0.55, 1.0) * flick; a = 0.6; }
    } else if (g.kind == 3u) {
        // A spark: white-hot to dull red as it flies, solid.
        col = mix(vec3<f32>(1.0, 0.9, 0.55), vec3<f32>(0.85, 0.22, 0.04), f);
        a = 1.0 - 0.5 * f;
    } else {
        // Smoke: warm brown-grey, darker than the backdrop's haze and lighter than its shadows, so it reads over both;
        // thin, fading in over its first quarter second and out with age.
        col = mix(vec3<f32>(0.3, 0.26, 0.22), vec3<f32>(0.2, 0.2, 0.21), f) * (0.9 + 0.1 * flick);
        a = 0.5 * (1.0 - f) * min(g.age * 4.0, 1.0);
    }
    put(c, col, a);
    var e = vec3<f32>(0.0);
    if (ctl.hdr != 0u && (g.kind == 1u || g.kind == 3u)) {
        e = to_linear(col) * a * select(SPARK_GAIN, FLAME_GAIN, g.kind == 1u) * (1.0 - f) * (1.0 - f);
        emit_add(c, e);
    }
    // A flame pixel draws its last place too, a shade darker (ADR 0083): a streak along its path, so the flame reads
    // as rising strands rather than specks.
    if (g.kind == 1u || g.kind == 3u) {
        let back = vec2<i32>(floor((g.x - g.v * 0.02) / P.s)) - vec2<i32>(ctl.vx0, ctl.vy0);
        if (any(back != p) && back.x >= 0 && back.y >= 0 && back.x < i32(ctl.vw) && back.y < i32(ctl.vh)) {
            put(u32(back.y) * ctl.vw + u32(back.x), col * 0.8, a * 0.7);
            if (ctl.hdr != 0u) { emit_add(u32(back.y) * ctl.vw + u32(back.x), e * 0.5); }
        }
    }
}

// Colour `col` at alpha `a` over pixel c.
fn put(c: u32, col: vec3<f32>, a: f32) {
    let w = img[c];
    let see = ctl.clear != 0u && (w >> 24u) < 0xfeu;
    let a0 = select(1.0, f32(w >> 24u) / 255.0, see);
    let o = mix(vec3<f32>(f32(w & 255u), f32((w >> 8u) & 255u), f32((w >> 16u) & 255u)) / 255.0, col, a);
    let b = vec3<u32>(round(clamp(o, vec3<f32>(0.0), vec3<f32>(1.0)) * 255.0));
    let alpha = select(w & 0xff000000u, min(u32(round((a0 * (1.0 - a) + a) * 255.0)), 0xfdu) << 24u, see);
    img[c] = alpha | b.x | (b.y << 8u) | (b.z << 16u);
}
