// The tank's glass (ADR 0050): what `relief` does to a frame column once the march is done. Follows `relief.wgsl` in
// its module. Holes are the sky or the background; water seen through to the back of the tank takes all its colour,
// darkened by the depth; and where the front's water meets the glass, its edge as a tank's shows it: the surface line
// lightened, and under it a narrow band darkened where the meniscus bends the light away, fading down the water.
//
// Lightening of the front's top surface row toward LINE_TINT, and the darkening of the row under the drawn surface
// rows, falling by e every FALL rows below it. BAND rows in all from the top surface row: the loop's ceiling.
const LINE: f32 = 0.35;
const LINE_TINT = vec3<f32>(0.92, 0.97, 1.0);
const DARK: f32 = 0.45;
const FALL: f32 = 1.2;
const BAND: u32 = 6u;

// Column x of `deep`, fh rows, after the march: the sky over row `top`, the water seen through, and the meniscus under
// `line`, one over the front's top surface row as drawn (0 for none), down to the ground at the glass, row `bed`.
fn finish(x: u32, fh: u32, n: u32, top: f32, line: u32, bed: f32) {
    let w = ctl.vw;
    let pv = ctl.prov != 0u;
    // Above the horizon the sky; a hole under a nearer surface shows the background.
    let sky_from = u32(clamp(round(top), 0.0, f32(fh)));
    for (var r = 0u; r < MAX_ROWS; r++) {
        if (r >= fh) { break; }
        let c = deep[r * w + x];
        if (c == 0u) {
            deep[r * w + x] = select(look[0], sky(f32(r) + 0.5), r >= sky_from);
            if (pv) { deep[w * ctl.vh + r * w + x] = prov_far(select(P_BACKGROUND, P_SKY, r >= sky_from), n - 1u, x); }
        }
        if ((c & 0xff000000u) == SEE) {
            deep[r * w + x] = fogged(rgbf(c) * (1.0 - 0.3 * (1.0 - exp(-ABSORB * f32(n - 1u)))), f32(n - 1u));
            if (pv) { retag(r * w + x, P_THROUGH, f32(n - 1u)); }
        }
    }
    for (var k = 0u; k < BAND; k++) {
        if (k >= line) { break; }
        let r = line - 1u - k;
        if (r >= fh || f32(r) + 0.5 <= bed) { break; }
        let c = rgbf(deep[r * w + x]);
        if (k == 0u) {
            deep[r * w + x] = pack(mix(c, LINE_TINT, LINE));
            if (pv) { retag(r * w + x, P_MENISCUS, -FORE); }
        } else if (k >= MENISCUS) {
            deep[r * w + x] = pack(c * (1.0 - DARK * exp(-f32(k - MENISCUS) / FALL)));
            if (pv) { retag(r * w + x, P_MENISCUS, -FORE); }
        }
    }
}

// Frame pixel i's provenance with its kind and depth replaced, its flat and column kept.
fn retag(i: u32, kind: u32, t: f32) {
    let o = ctl.vw * ctl.vh + i;
    deep[o] = (deep[o] & ~0xfffu) | (prov_word(kind, t, 0u, 0u) & 0xfffu);
}
