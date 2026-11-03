// The overlays (ADR 0074), put after view.wgsl in the same module: with `ctl.mode` 1 the temperature (ADR 0048), with
// 2 the pressure, tint each drawn particle's pixel over a fifth of its own colour; with 0, a boiling liquid's bubbles.
// Terrain and air are left as they are, so with `clear` the air stays see-through over a page's backdrop.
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

// Bubbles (ADR 0083), with no overlay on: a liquid holding vapour (ADR 0057) shows it as bubbles rising through it at
// heat.wgsl's `bubble_rise`, more of them the more it holds, so a pan heated from below fizzes at the floor first,
// where the water above is still cool enough to take the vapour back, and rolls to the surface once it is all at the
// boil. The bubbles are a lattice of BUBBLE px cells sliding up with the clock, a column's speed its own; a cell holds
// a bubble by its hash against the liquid's vapour share, one pixel, a little ring or a larger one. Look numbers.
const BUBBLE: f32 = 6.0;
fn bhash(a: i32, b: i32, salt: u32) -> f32 {
    var v = (bitcast<u32>(a) * 0x8da6b343u) ^ (bitcast<u32>(b) * 0xd8163841u) ^ salt;
    v = (v ^ (v >> 16u)) * 0x7feb352du;
    v = (v ^ (v >> 15u)) * 0x846ca68bu;
    return f32((v ^ (v >> 16u)) >> 8u) / 16777216.0;
}
fn bubbles(c: u32) {
    let k = drawn(c);
    if (k == 0u || k > P.np) { return; }
    let m = 24u * clamp(parts[k - 1u].m & 0xffffu, 1u, arrayLength(&heat) / 24u - 1u);
    let lv = heat[m + 14u];
    if (lv <= 0.0) { return; }
    // heat.wgsl's `past_boil` over the latent heat: the share of the particle held as vapour.
    let h = state[k - 1u].h;
    let share = max((heat[m + 5u] + (h - clamp(h, heat[m + 6u], heat[m + 7u])) / heat[m + 1u] - heat[m + 13u]) * heat[m + 1u], 0.0) / lv;
    if (share <= 0.0) { return; }
    let wx = f32(ctl.vx0 + i32(c % ctl.vw)) + 0.5;
    let wy = f32(ctl.vy0 + i32(c / ctl.vw)) + 0.5;
    let col = i32(floor(wx / BUBBLE));
    let rise = heat[10] / P.s * (0.7 + 0.6 * bhash(col, 0, 0x2545f491u));
    let y = wy - ctl.clock * rise - 97.0 * bhash(col, 1, 0x9e3779b9u);
    let row = i32(floor(y / BUBBLE));
    let r = bhash(col, row, 0x27d4eb2fu);
    if (r >= clamp(0.06 + 3.0 * sqrt(share), 0.0, 0.6)) { return; }
    // The bubble's centre in its cell, wobbling a pixel side to side; its size from the hash, bigger with more vapour.
    let big = bhash(col, row, 0x85ebca6bu) < 0.15 + share * 4.0;
    let wob = select(round(sin(ctl.clock * 9.0 + 40.0 * r)), 0.0, big);
    let cx = f32(col) * BUBBLE + 2.0 + floor(2.0 * bhash(col, row, 0x165667b1u)) + wob;
    let cy = f32(row) * BUBBLE + 2.0 + floor(2.0 * bhash(col, row, 0xd3a2646cu));
    let d = vec2<f32>(floor(wx) - cx, floor(y) - cy);
    let d2 = dot(d, d);
    let size = select(select(0.0, 1.0, r < 0.6 * clamp(0.06 + 3.0 * sqrt(share), 0.0, 0.6)), 2.0, big);
    var lift = 0.0;
    if (size == 0.0 && d2 < 0.5) { lift = 0.45; }
    if (size == 1.0) { lift = select(select(0.0, 0.12, d2 < 0.5), 0.55, d2 > 0.5 && d2 < 1.5); }
    if (size == 2.0) { lift = select(select(0.0, 0.15, d2 < 2.5), 0.55, d2 >= 2.5 && d2 < 5.5); }
    // The rim's upper left catches the light.
    if (lift > 0.5 && d.x <= 0.0 && d.y >= 0.0) { lift = 0.8; }
    if (lift == 0.0) { return; }
    let own = vec3<f32>(f32(img[c] & 255u), f32((img[c] >> 8u) & 255u), f32((img[c] >> 16u) & 255u)) / 255.0;
    let o = mix(own, vec3<f32>(0.82, 0.92, 0.98), lift);
    let b = vec3<u32>(round(clamp(o, vec3<f32>(0.0), vec3<f32>(1.0)) * 255.0));
    img[c] = (img[c] & 0xff000000u) | b.x | (b.y << 8u) | (b.z << 16u);
}

@compute @workgroup_size(256)
fn overlay(@builtin(global_invocation_id) id: vec3<u32>) {
    let c = idx(id);
    if (c >= npix() || ctl.mode > 2u || terrain(c) != 0u) { return; }
    if (ctl.mode == 0u) { bubbles(c); return; }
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
