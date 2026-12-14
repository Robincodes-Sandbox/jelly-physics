// The overlays (ADR 0074), put after view.wgsl in the same module: with `ctl.mode` 1 the temperature (ADR 0048), with
// 2 the pressure, tint each drawn particle's pixel over a fifth of its own colour; with 0, a boiling liquid's bubbles.
// Terrain and air are left as they are, so with `clear` the air stays see-through over a page's backdrop.
// The projection's potential, solver.x[0]: p = phi rho_ref h / dt (friction.wgsl `pressure`). rho_ref is cfg.a's bits.
@group(0) @binding(11) var<storage, read_write> phi: array<f32>;

// The pressure ramp's top, Pa: 3 m of water, so a pool a few tens of centimetres deep still reads on the root scale.
const P_FULL: f32 = 3.0e4;
// Suction reads magenta from this much below zero, Pa.
const P_SUCK: f32 = 2.0e3;

// The temperature view, from 20 C: cold blue, ambient grey, then yellow, orange, red and white hot at 3000 C. Hot
// steps are on the square root so a warm bath and lava both read.
fn thermal_colour(t: f32) -> vec3<f32> {
    if (t < 0.0) {
        let a = clamp(-t / 70.0, 0.0, 1.0);
        return mix(vec3<f32>(0.45, 0.47, 0.5), vec3<f32>(0.1, 0.25, 0.95), sqrt(a));
    }
    let a = sqrt(clamp(t / 2980.0, 0.0, 1.0));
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

// Glow (ADR 0083, pixel-game-4#92): matter past the Draper point shines by its temperature, dull red at 525 C through
// cherry and orange to yellow at 1200 C, and lights what is near it. Matter that came into the world hot (lava) is a
// dark crust once it cools below the glow; anything else heated that far keeps its colour under the glow. The light:
// `glow_sum` totals each GLOW_TILE px tile's glow into the view's density buffer, free once `column` is done with it;
// fixed-length rays gather light through the intervening tiles (ADR 0136), lighting matter
// and the air over a page's backdrop with it, premultiplied, so it adds. Look numbers, on the Draper point.
const GLOW_TILE: u32 = 8u;
const GLOW_REACH: i32 = 8;
const GLOW_LIGHT: vec3<f32> = vec3<f32>(1.0, 0.48, 0.16);

// Temperature C of drawn particle k (1-based), and that of its material at spawn.
fn temp_c(k: u32) -> vec2<f32> {
    let m = MAT_ROW * clamp(parts[k - 1u].m & 0xffffu, 1u, arrayLength(&heat) / MAT_ROW - 1u);
    let h = state[k - 1u].h;
    let h0 = heat[m + 4u];
    let lo = heat[m + 6u];
    let hi = heat[m + 7u];
    return vec2<f32>(heat[m + 5u] + (h - clamp(h, lo, hi)) / heat[m + 1u], heat[m + 5u] + (h0 - clamp(h0, lo, hi)) / heat[m + 1u]) + 20.0;
}
// How strongly matter at t C glows, 0 to 1.
fn glow_of(t: f32) -> f32 { return smoothstep(525.0, 1150.0, t); }
fn glow_colour(t: f32) -> vec3<f32> {
    let x = clamp((t - 525.0) / 675.0, 0.0, 1.0);
    let c = vec3<f32>(0.55 + 0.45 * sqrt(x), 0.06 + 0.72 * x * x, 0.02 + 0.32 * x * x * x);
    // Past 1200 C (pixel-game-4#135) the ramp goes on from yellow-orange to white-yellow at 2500 C.
    return mix(c, vec3<f32>(1.0, 0.93, 0.78), clamp((t - 1200.0) / 1300.0, 0.0, 1.0));
}
// heat.wgsl's `past_boil` over the latent heat: the share of drawn particle k held as vapour, 0 for what doesn't boil.
fn vapour_share(k: u32) -> f32 {
    let m = MAT_ROW * clamp(parts[k - 1u].m & 0xffffu, 1u, arrayLength(&heat) / MAT_ROW - 1u);
    let lv = heat[m + 14u];
    if (lv <= 0.0) { return 0.0; }
    let h = state[k - 1u].h;
    return max((heat[m + 5u] + (h - clamp(h, heat[m + 6u], heat[m + 7u])) / heat[m + 1u] - heat[m + 13u]) * heat[m + 1u], 0.0) / lv;
}
fn glow_tiles() -> vec2<u32> { return vec2<u32>((ctl.vw + GLOW_TILE - 1u) / GLOW_TILE, (ctl.vh + GLOW_TILE - 1u) / GLOW_TILE); }

var<workgroup> glow_acc: array<atomic<u32>, 4>;
var<workgroup> glow_busy: array<atomic<u32>, 4>;

// One thread a pixel, a workgroup's 256 being four whole tiles summed in workgroup memory: one thread a tile walking
// its 64 pixels cost 0.28 ms on an M-series GPU, too few threads to hide the reads. A tile's top bit says something in
// it glows, was spawned hot or boils, so the overlay can pass over the rest without reading their particles.
@compute @workgroup_size(256)
fn glow_sum(@builtin(global_invocation_id) id: vec3<u32>, @builtin(local_invocation_index) li: u32) {
    if (li < 4u) { atomicStore(&glow_acc[li], 0u); atomicStore(&glow_busy[li], 0u); }
    workgroupBarrier();
    let i = idx(id);
    let n = glow_tiles();
    let tile = i / (GLOW_TILE * GLOW_TILE);
    let on = tile < n.x * n.y && ctl.mode == 0u;
    if (on) {
        let px = i % (GLOW_TILE * GLOW_TILE);
        let x = (tile % n.x) * GLOW_TILE + px % GLOW_TILE;
        let y = (tile / n.x) * GLOW_TILE + px / GLOW_TILE;
        if (x < ctl.vw && y < ctl.vh) {
            let c = y * ctl.vw + x;
            let tslot = li / (GLOW_TILE * GLOW_TILE);
            let solid = terrain(c);
            if (solid != 0u) {
                let skin = solid >> 24u;
                if (skin >= 96u && skin < 224u) {
                    let hot = ctl.gelatin[(skin - 96u) >> 5u].deep.w;
                    atomicAdd(&glow_acc[tslot], (2u << 17u) + u32(hot * 880.0));
                } else {
                    atomicAdd(&glow_acc[tslot], 18u << 17u);
                }
            } else {
                let k = drawn(c);
                if (k != 0u && k <= P.np) {
                    let wet = (atomicLoad(&flags[c]) & LIQUID) != 0u;
                    let t = temp_c(k);
                    let g = glow_of(t.x);
                    atomicAdd(&glow_acc[tslot], (select(6u, 1u, wet) << 17u) + u32(g * 1024.0));
                    if (g > 0.0 || glow_of(t.y) > 0.5 || vapour_share(k) > 0.0) { atomicOr(&glow_busy[tslot], 1u); }
                }
            }
        }
    }
    workgroupBarrier();
    if (on && i % (GLOW_TILE * GLOW_TILE) == 0u) {
        let slot = li / (GLOW_TILE * GLOW_TILE);
        // Low 17 bits are thermal emission, the next 14 optical thickness, the top bit bubbles.
        atomicStore(&dens[tile], atomicLoad(&glow_acc[slot]) | (atomicLoad(&glow_busy[slot]) << 31u));
        atomicStore(&dens[2u * n.x * n.y + tile], 0u);
    }
}

fn energy(q: u32, count: u32, i: u32) -> f32 {
    let flame = atomicLoad(&dens[2u * count + i]);
    return min(1.8, (f32(q & 131071u) + f32(flame)) / 65536.0);
}

// Gather from sixteen directions. Read each emitter before attenuating the ray through
// that tile. Finite range and the angular integral's distance weight bound the work.
@compute @workgroup_size(256)
fn glow_transport(@builtin(global_invocation_id) id: vec3<u32>) {
    let i = idx(id);
    let n = glow_tiles();
    let count = n.x * n.y;
    if (i >= count || ctl.mode != 0u) { return; }
    var light = 0.0;
    if (ctl.light != 0u) {
        let pos = vec2<i32>(i32(i % n.x), i32(i / n.x));
        light = 0.56 * energy(atomicLoad(&dens[i]), count, i);
        for (var a = 0; a < 16; a++) {
            let angle = 0.39269908 * f32(a);
            let dir = vec2<f32>(cos(angle), sin(angle));
            var transmission = 1.0;
            for (var r = 1; r <= GLOW_REACH; r++) {
                let p = pos + vec2<i32>(round(dir * f32(r)));
                if (any(p < vec2<i32>(0)) || any(p >= vec2<i32>(n))) { break; }
                let j = u32(p.y) * n.x + u32(p.x);
                let q = atomicLoad(&dens[j]);
                light += transmission * energy(q, count, j) * (0.165 / (0.4 + f32(r)));
                transmission *= 0.83 * exp2(-f32((q >> 17u) & 16383u) / 280.0);
                if (transmission < 0.008) { break; }
            }
        }
    }
    atomicStore(&dens[count + i], u32((1.5 - 1.5 * exp(-light * 0.93)) * 1024.0));
}

// The glow's light at pixel c, 0 to 1.5: the four nearest tiles' light, bilinear between their centres.
fn glow_light(c: u32) -> f32 {
    let n = glow_tiles();
    let p = vec2<f32>(f32(c % ctl.vw), f32(c / ctl.vw)) + 0.5;
    let u = p / f32(GLOW_TILE) - 0.5;
    let f = fract(u);
    let a = vec2<i32>(floor(u));
    let hi = vec2<i32>(n) - 1;
    let x0 = u32(clamp(a.x, 0, hi.x));
    let x1 = u32(clamp(a.x + 1, 0, hi.x));
    let y0 = u32(clamp(a.y, 0, hi.y));
    let y1 = u32(clamp(a.y + 1, 0, hi.y));
    let o = n.x * n.y;
    let l00 = f32(atomicLoad(&dens[o + y0 * n.x + x0]));
    let l10 = f32(atomicLoad(&dens[o + y0 * n.x + x1]));
    let l01 = f32(atomicLoad(&dens[o + y1 * n.x + x0]));
    let l11 = f32(atomicLoad(&dens[o + y1 * n.x + x1]));
    return mix(mix(l00, l10, f.x), mix(l01, l11, f.x), f.y) / 1024.0;
}

// The emission (emit.wgsl) at the lava's spawn, 1150 C (materials.toml), over white; T_ref in kelvin; and the most
// the T^4 is let reach, 16 times the reference, about 2580 C. Look numbers but the law's exponent: HOT_GAIN puts the
// brightest lava a stop and a quarter over white (hdrstrip lava: 2.4, 0.6 at a gain of 1), within the exposure's
// reach.
const HOT_GAIN: f32 = 4.0;
const HOT_REF_K: f32 = 1423.15;
const HOT_CAP: f32 = 16.0;
fn emit_add(c: u32, e: vec3<f32>) {
    let a = emit_at() + c;
    atomicStore(&dens[a], pack9e5(unpack9e5(atomicLoad(&dens[a])) + e));
}

fn put_rgb(c: u32, o: vec3<f32>) {
    let b = vec3<u32>(round(clamp(o, vec3<f32>(0.0), vec3<f32>(1.0)) * 255.0));
    img[c] = (img[c] & 0xff000000u) | b.x | (b.y << 8u) | (b.z << 16u);
}

// Glow and its light at pixel c, before the bubbles.
fn glow(c: u32, l: f32) {
    let w = img[c];
    let own = vec3<f32>(f32(w & 255u), f32((w >> 8u) & 255u), f32((w >> 16u) & 255u)) / 255.0;
    let k = select(0u, drawn(c), terrain(c) == 0u);
    if (k != 0u && k <= P.np) {
        let t = temp_c(k);
        let g = glow_of(t.x);
        let base = select(own, own * mix(0.32, 1.0, g), glow_of(t.y) > 0.5);
        // The glow over the material's own colour, its grain kept: the colour's value scales the glow.
        let grain = 0.6 + 0.8 * dot(own, vec3<f32>(0.3, 0.5, 0.2));
        put_rgb(c, mix(base, glow_colour(t.x) * grain * 1.1, g * 0.75) + base * GLOW_LIGHT * l * 0.9 * (1.0 - g));
        if (ctl.hdr != 0u && g > 0.0) {
            // Past white (pixel-game-4#195): the glow's colour by its strength and by the Stefan-Boltzmann T^4 over the
            // lava's spawn temperature, so lava at its spawn shines HOT_GAIN over white and hotter matter more.
            let r = (t.x + 273.15) / HOT_REF_K;
            emit_add(c, to_linear(glow_colour(t.x)) * grain * g * HOT_GAIN * min(r * r * r * r, HOT_CAP));
        }
        return;
    }
    if (l < 0.01) { return; }
    let see = ctl.clear != 0u && (w >> 24u) < 0xfeu;
    if (see) {
        // Over the backdrop: added light, premultiplied, the alpha left as it is.
        put_rgb(c, own + GLOW_LIGHT * l * 0.48);
    } else {
        put_rgb(c, own + own * GLOW_LIGHT * l * 1.1 + GLOW_LIGHT * l * 0.13);
    }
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
    let share = vapour_share(k);
    if (share <= 0.0) { return; }
    let wx = f32(ctl.vx0 + i32(c % ctl.vw)) + 0.5;
    let wy = f32(ctl.vy0 + i32(c / ctl.vw)) + 0.5;
    let col = i32(floor(wx / BUBBLE));
    let rise = heat[10] / P.s * (0.7 + 0.6 * bhash(col, 0, 0x2545f491u));
    let y = wy - ctl.clock * rise - 97.0 * bhash(col, 1, 0x9e3779b9u);
    let row = i32(floor(y / BUBBLE));
    let r = bhash(col, row, 0x27d4eb2fu);
    if (r >= clamp(0.15 + 5.0 * sqrt(share), 0.0, 0.7)) { return; }
    // The bubble's centre in its cell, wobbling a pixel side to side; its size from the hash, bigger with more vapour.
    let big = bhash(col, row, 0x85ebca6bu) < 0.15 + share * 4.0;
    let wob = select(round(sin(ctl.clock * 9.0 + 40.0 * r)), 0.0, big);
    let cx = f32(col) * BUBBLE + 2.0 + floor(2.0 * bhash(col, row, 0x165667b1u)) + wob;
    let cy = f32(row) * BUBBLE + 2.0 + floor(2.0 * bhash(col, row, 0xd3a2646cu));
    let d = vec2<f32>(floor(wx) - cx, floor(y) - cy);
    let d2 = dot(d, d);
    let size = select(select(0.0, 1.0, r < 0.6 * clamp(0.15 + 5.0 * sqrt(share), 0.0, 0.7)), 2.0, big);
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
    if (c >= npix() || ctl.mode > 3u) { return; }
    if (ctl.mode == 0u) {
        // Tiles with nothing hot or boiling in them and no light reaching them are left as they are.
        let busy = (atomicLoad(&dens[(c / ctl.vw / GLOW_TILE) * glow_tiles().x + (c % ctl.vw) / GLOW_TILE]) >> 31u) != 0u;
        let l = glow_light(c);
        if (!busy && l < 0.01) { return; }
        glow(c, l);
        if (busy && terrain(c) == 0u) { bubbles(c); }
        return;
    }
    if (terrain(c) != 0u) { return; }
    let k = drawn(c);
    if (k == 0u || k > P.np) { return; }
    var tint: vec3<f32>;
    if (ctl.mode == 1u) {
        let m = MAT_ROW * clamp(parts[k - 1u].m & 0xffffu, 1u, arrayLength(&heat) / MAT_ROW - 1u);
        // heat.wgsl's `temp`: c, then the melting point and the plateau's ends.
        let h = state[k - 1u].h;
        tint = thermal_colour(heat[m + 5u] + (h - clamp(h, heat[m + 6u], heat[m + 7u])) / heat[m + 1u]);
    } else if (ctl.mode == 2u) {
        tint = pressure_colour(pressure_at(k - 1u));
    } else {
        tint = settle_colour(k - 1u);
    }
    let own = vec3<f32>(f32(img[c] & 255u), f32((img[c] >> 8u) & 255u), f32((img[c] >> 16u) & 255u)) / 255.0;
    let o = mix(own, tint, 0.8);
    let b = vec3<u32>(round(clamp(o, vec3<f32>(0.0), vec3<f32>(1.0)) * 255.0));
    img[c] = (img[c] & 0xff000000u) | b.x | (b.y << 8u) | (b.z << 16u);
}
