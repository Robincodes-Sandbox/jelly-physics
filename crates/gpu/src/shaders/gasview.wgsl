// Fire and smoke pixels drawn over the picture (ADR 0074), after the air: each slot of gas.wgsl writes its own pixel.
// Fire goes from a pale yellow core through orange to a dull red as it ages, each pixel's brightness flickering with
// its noise; smoke is a grey that fades out over its life. Over a page's backdrop (`clear`) both are premultiplied
// like airview.wgsl's smoke, so the air stays see-through around them. Look numbers throughout.
struct Gas { x: vec2<f32>, v: vec2<f32>, age: f32, life: f32, kind: u32, seed: u32 }
@group(0) @binding(2) var<storage, read_write> img: array<u32>;
@group(0) @binding(3) var<storage, read_write> ctl: Ctl;
@group(0) @binding(4) var<storage, read_write> gas: array<Gas>;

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
        let core = vec3<f32>(1.0, 0.93, 0.6);
        let mid = vec3<f32>(1.0, 0.55, 0.12);
        let end = vec3<f32>(0.75, 0.16, 0.05);
        col = select(mix(mid, end, (f - 0.4) / 0.6), mix(core, mid, f / 0.4), f < 0.4) * flick;
        a = 1.0 - 0.4 * f;
    } else {
        col = vec3<f32>(0.34, 0.33, 0.32) * (0.9 + 0.1 * flick);
        a = 0.6 * (1.0 - f) * min(g.age * 4.0, 1.0);
    }
    let w = img[c];
    let see = ctl.clear != 0u && (w >> 24u) < 0xfeu;
    let a0 = select(1.0, f32(w >> 24u) / 255.0, see);
    let o = mix(vec3<f32>(f32(w & 255u), f32((w >> 8u) & 255u), f32((w >> 16u) & 255u)) / 255.0, col, a);
    let b = vec3<u32>(round(clamp(o, vec3<f32>(0.0), vec3<f32>(1.0)) * 255.0));
    let alpha = select(w & 0xff000000u, min(u32(round((a0 * (1.0 - a) + a) * 255.0)), 0xfdu) << 24u, see);
    img[c] = alpha | b.x | (b.y << 8u) | (b.z << 16u);
}
