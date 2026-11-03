// The overlays (ADR 0074), put after view.wgsl in the same module: with `ctl.mode` 1 the temperature (ADR 0048), with
// 2 the pressure, tint each drawn particle's pixel over a fifth of its own colour. Terrain and air are left as they
// are, so with `clear` the air stays see-through over a page's backdrop.
// The projection's potential, solver.x[0]: p = phi rho_ref h / dt (friction.wgsl `pressure`). rho_ref is cfg.a's bits.
@group(0) @binding(11) var<storage, read_write> phi: array<f32>;

// The pressure ramp's top, Pa: 3 m of water, so a pool a few tens of centimetres deep still reads on the root scale.
const P_FULL: f32 = 3.0e4;
// Suction reads magenta from this much below zero, Pa.
const P_SUCK: f32 = 2.0e3;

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

// The pressure view, gauge Pa: deep navy at the surface through teal and green to pale yellow at P_FULL, on the
// square root; suction in magenta. Its own hues, so a glance tells it from the temperature view.
fn pressure_colour(p: f32) -> vec3<f32> {
    if (p < 0.0) {
        return mix(vec3<f32>(0.1, 0.12, 0.32), vec3<f32>(0.85, 0.2, 0.75), sqrt(clamp(-p / P_SUCK, 0.0, 1.0)));
    }
    let a = sqrt(clamp(p / P_FULL, 0.0, 1.0));
    let stops = array<vec3<f32>, 4>(
        vec3<f32>(0.1, 0.12, 0.32), vec3<f32>(0.08, 0.5, 0.6), vec3<f32>(0.55, 0.82, 0.3), vec3<f32>(1.0, 0.96, 0.62));
    let x = a * 3.0;
    let i = min(u32(x), 2u);
    return mix(stops[i], stops[i + 1u], x - f32(i));
}

// Pressure in the cell under particle k, Pa; 0 outside the grid.
fn pressure_at(k: u32) -> f32 {
    let g = (parts[k].x - vec2<f32>(P.ox, P.oy)) / P.h;
    if (g.x < 0.0 || g.y < 0.0 || g.x >= f32(P.nx) || g.y >= f32(P.ny)) { return 0.0; }
    return phi[u32(g.y) * P.nx + u32(g.x)] * bitcast<f32>(cfg.a) * P.h / P.dt;
}

@compute @workgroup_size(256)
fn overlay(@builtin(global_invocation_id) id: vec3<u32>) {
    let c = idx(id);
    if (c >= npix() || ctl.mode == 0u || ctl.mode > 2u || terrain(c) != 0u) { return; }
    let k = drawn(c);
    if (k == 0u || k > P.np) { return; }
    var tint: vec3<f32>;
    if (ctl.mode == 1u) {
        let m = 24u * clamp(parts[k - 1u].m & 0xffffu, 1u, arrayLength(&heat) / 24u - 1u);
        // heat.wgsl's `temp`: c, then the melting point and the plateau's ends.
        let h = state[k - 1u].h;
        tint = thermal_colour(heat[m + 5u] + (h - clamp(h, heat[m + 6u], heat[m + 7u])) / heat[m + 1u]);
    } else {
        tint = pressure_colour(pressure_at(k - 1u));
    }
    let own = vec3<f32>(f32(img[c] & 255u), f32((img[c] >> 8u) & 255u), f32((img[c] >> 16u) & 255u)) / 255.0;
    let o = mix(own, tint, 0.8);
    let b = vec3<u32>(round(clamp(o, vec3<f32>(0.0), vec3<f32>(1.0)) * 255.0));
    img[c] = (img[c] & 0xff000000u) | b.x | (b.y << 8u) | (b.z << 16u);
}
