// Each column from the top: depth counts liquid pixels from the surface and carries across a gap, and the material is
// the last splat's, carried down to pixels no particle reached; nothing is drawn above the column's first. A body's
// pixel (tags below 0xff, look.rs) counts as depth, so water under a floating body shades as deep as it lies; dry ground
// restarts it in the single slice. The terrain goes over the top. A hidden pixel keeps its colour; through the
// front flat the column notes its solid top, the row below which it drew no background, for `hidden` next frame.
//
// A walk down a whole column is a chain of 672 dependent steps on 1225 threads, too few to hide its latency (0.14 ms,
// over half the view). So the column is cut into segments of SEG rows walked in parallel: `column_sum` walks each
// segment twice, once coming in with no material and once with one (only whether there is one changes the depth), and
// keeps what it does to the depth and the material; `column_join` runs down each column's segments with those, giving
// each segment the state it starts in; `column` walks each segment again from that state and draws. Same pixels, same
// result. The box sum's density buffer, done with by then, holds the segments' words (`sum_at`, `in_at`).
const SEG: u32 = 32u;
// A segment's material when it came in with one and set none of its own.
const INHERIT: u32 = 0xffffu;
fn nseg() -> u32 { return (ctl.vh + SEG - 1u) / SEG; }
// In `dens`: per segment and column, four words of `column_sum` (depth then material, coming in without a material
// and then with one), then two of `column_join` (the depth and material it starts with), then one of `column_sum`'s:
// the segment's highest liquid row plus one, 0 for none.
fn sum_at(s: u32, x: u32) -> u32 { return 4u * (s * ctl.vw + x); }
fn in_at(s: u32, x: u32) -> u32 { return 4u * nseg() * ctl.vw + 2u * (s * ctl.vw + x); }
fn top_at(s: u32, x: u32) -> u32 { return 6u * nseg() * ctl.vw + s * ctl.vw + x; }
// A trough in the liquid's surface no wider than twice TROUGH_REACH (the reach that closes a grain bed's void) is
// lit as the lower of its two rims: daylight comes down through the whole surface round it, so the depth below a
// narrow dip starts at the rims' level, not the dip's floor. Without it the cavity a falling stream opens in a pool
// (5 to 12 px deep in sandflecks) drew a shaft of shallow water down to the bed, a stream's width, which read as the
// sand turning to water (pixel-game-4#216); the ripples' one-pixel bumps drew faint vertical stripes the same way. At
// most TROUGH_MAX deeper, so the pool between two jets falling a few pixels apart (both rims high) is shaded no
// deeper than that.
const TROUGH_REACH: u32 = 7u;
const TROUGH_MAX: u32 = 14u;
fn surface(x: u32) -> u32 {
    for (var s = 0u; s < 2048u; s++) {
        if (s >= nseg()) { break; }
        let v = atomicLoad(&dens[top_at(s, x)]);
        if (v != 0u) { return v; }
    }
    return 0u;
}
// The depth column x's walk starts with: how far its surface lies under the lower of the highest surfaces within
// TROUGH_REACH either side, at most TROUGH_MAX; 0 if either side has no liquid.
fn trough(x: u32) -> u32 {
    let own = surface(x);
    if (own == 0u) { return 0u; }
    var l = 0u; var r = 0u;
    for (var d = 1u; d <= TROUGH_REACH; d++) {
        if (x >= d) { l = max(l, surface(x - d)); }
        if (x + d < ctl.vw) { r = max(r, surface(x + d)); }
    }
    let rim = min(l, r);
    return select(0u, min(rim - own, TROUGH_MAX), rim > own);
}
// Bit 31 of a depth word: the segment restarted the depth, so the rest is the depth it leaves, not an addition.
const RESTART: u32 = 0x80000000u;

// Segment s of column x from depth d0 and material m0: (RESTART if it restarted, the depth it leaves, the material it
// leaves). With `draw`, writes the pixels as well.
fn col_walk(x: u32, s: u32, d0: u32, m0: u32, draw: bool) -> vec3<u32> {
    let bg = look[0];
    let clear = ctl.clear != 0u && ctl.nflat <= 1u;
    var depth = d0;
    var mat = m0;
    var restart = 0u;
    var top = select(0.0, ctl.fh, ctl.nflat > 1u);
    let y0 = i32(ctl.vh) - 1 - i32(s * SEG);
    for (var i = 0; i < i32(SEG); i++) {
        let y = y0 - i;
        if (y < 0) { break; }
        let c = u32(y) * ctl.vw + x;
        let fl = atomicLoad(&flags[c]);
        let k = atomicLoad(&tag[c]);
        if ((fl & HIDDEN) != 0u) {
            // Left as it was, the material still carried down; a row between flats starts the next flat afresh.
            if (k != 0u) { mat = k & 63u; }
            if (gap(u32(y))) { mat = 0u; }
            depth = 0u;
            restart = RESTART;
            continue;
        }
        var col = bg;
        let t = terrain(c);
        if (t != 0u && (t >> 24u) < 0xffu) {
            // An exposed body above the waterline contributes no optical path.
            if (cfg.c == 0u || mat != 0u) { depth += 1u; }
        } else if ((fl & LIQUID) == 0u) {
            // Air or gas in the liquid is a gap that depth carries across: the column under an underwater bubble is deep
            // water, not a fresh surface (pixel-game-4#188). Dry ground restarts it. A column with no liquid
            // above holds depth 0, so open air to the sky needs no rule of its own. A grain under the liquid's material
            // adds a pixel, one optical depth for every pixel of matter (jp_render light.rs): uncounted, the water
            // under a stream of sand falling through a pool drew a stream's width paler (pixel-game-4#216).
            if (t != 0u) {
                // Carry the optical path through an immersed rim. A dry face
                // still separates pools on different shelves.
                if (cfg.c != 0u && mat != 0u && c >= ctl.vw && c + ctl.vw < npix() &&
                    (terrain(c-ctl.vw) != 0u || (atomicLoad(&flags[c-ctl.vw]) & LIQUID) != 0u) &&
                    (terrain(c+ctl.vw) != 0u || (atomicLoad(&flags[c+ctl.vw]) & LIQUID) != 0u)) {
                    depth += 1u;
                } else {
                    depth = 0u;
                    restart = RESTART;
                }
            } else if (mat != 0u && atomicLoad(&tag[2u * npix() + c]) != 0u) {
                depth += 1u;
            }
        } else {
            // A detached stream must not cast its own depth into the
            // pool below. Keep the optical path through a submerged void.
            if (cfg.c != 0u && mat != 0u && c+6u*cfg.b*ctl.vw < npix() &&
                (atomicLoad(&flags[c+ctl.vw]) & LIQUID) == 0u) {
                var open = true;
                for (var j=1u; j<=18u; j++) {
                    if (j > 6u*cfg.b) { break; }
                    let q = c+j*ctl.vw;
                    if (terrain(q) != 0u || (atomicLoad(&flags[q]) & LIQUID) != 0u ||
                        atomicLoad(&tag[2u*npix()+q]) != 0u) { open = false; break; }
                }
                let mid = c+3u*cfg.b*ctl.vw;
                let r = 12u*cfg.b;
                if (open && (x < r || x+r >= ctl.vw ||
                    (atomicLoad(&flags[mid-r]) & atomicLoad(&flags[mid+r]) & LIQUID) == 0u)) {
                    depth = 0u;
                    restart = RESTART;
                }
            }
            if (k != 0u) { mat = k & 63u; }
            // The top of a body no particle splatted on (a pixel `seal` closed, or the box sum's rim): the material of
            // the nearest splat, rather than the background (pixel-game-4#49).
            if (mat == 0u) { mat = splat_near(i32(x), y); }
            if (mat != 0u) {
                if (draw) {
                    let fall = select(0u, FALLING, k != 0u && parts[min((k >> 6u) - 1u, P.np - 1u)].v.y < -FALL_M_S);
                    col = look[1u + ctl.nmat + slot(mat) * ctl.nramp + min(depth, ctl.nramp - 1u)];
                    let path = select(0u, min(depth, 2047u) << PATH_AT, cfg.c != 0u);
                    atomicOr(&flags[c], (mat << LMAT_AT) | fall | path);
                }
                depth += 1u;
            }
        }
        if (draw) {
            // The downstream light and air passes still see a solid body. The final pass applies translucency.
            let solid = select(t, (t & 0xffffffu) | 0xfe000000u, (t >> 24u) < 0xfeu);
            var out = select(col, solid, t != 0u);
            // A page with its own backdrop (`clear`, the plain view only) gets the air as clear, premultiplied: zero.
            if (clear && t == 0u && col == bg) { out = 0u; }
            img[c] = out;
            if ((out & 0xffffffu) == (bg & 0xffffffu) && f32(y) < top) { top = f32(y); }
        }
    }
    if (draw && ctl.nflat > 1u) { atomicMin(&flags[npix() + x], u32(top)); }
    return vec3<u32>(restart, depth, mat);
}

@compute @workgroup_size(256)
fn column_sum(@builtin(global_invocation_id) id: vec3<u32>) {
    let t = idx(id);
    let x = t % ctl.vw; let s = t / ctl.vw;
    if (s >= nseg()) { return; }
    let a = col_walk(x, s, 0u, 0u, false);
    let b = col_walk(x, s, 0u, INHERIT, false);
    let at = sum_at(s, x);
    atomicStore(&dens[at], a.x | a.y);
    atomicStore(&dens[at + 1u], a.z);
    atomicStore(&dens[at + 2u], b.x | b.y);
    atomicStore(&dens[at + 3u], b.z);
    var top = 0u;
    let y0 = i32(ctl.vh) - 1 - i32(s * SEG);
    for (var i = 0; i < i32(SEG); i++) {
        let y = y0 - i;
        if (y < 0) { break; }
        let c = u32(y) * ctl.vw + x;
        if ((atomicLoad(&flags[c]) & LIQUID) == 0u) { continue; }
        // Spray far above the pool must not become the rim of a trough.
        if (cfg.c != 0u && y >= i32(4u*cfg.b) &&
             ((atomicLoad(&flags[c - 2u*cfg.b*ctl.vw]) & atomicLoad(&flags[c - 4u*cfg.b*ctl.vw]) & LIQUID) == 0u)) { continue; }
        top = u32(y) + 1u; break;
    }
    atomicStore(&dens[top_at(s, x)], top);
}

@compute @workgroup_size(64)
fn column_join(@builtin(global_invocation_id) id: vec3<u32>) {
    let x = idx(id);
    if (x >= ctl.vw) { return; }
    if (ctl.nflat > 1u) { atomicStore(&flags[npix() + x], u32(ctl.fh)); }
    var d = trough(x);
    var m = 0u;
    // A view is at most 65536 rows (look.rs), so 2048 segments.
    for (var s = 0u; s < 2048u; s++) {
        if (s >= nseg()) { break; }
        atomicStore(&dens[in_at(s, x)], d);
        atomicStore(&dens[in_at(s, x) + 1u], m);
        let at = sum_at(s, x) + select(2u, 0u, m == 0u);
        let dw = atomicLoad(&dens[at]);
        let mw = atomicLoad(&dens[at + 1u]);
        d = select(d + dw, dw & ~RESTART, (dw & RESTART) != 0u);
        m = select(mw, m, mw == INHERIT);
    }
}

@compute @workgroup_size(256)
fn column(@builtin(global_invocation_id) id: vec3<u32>) {
    let t = idx(id);
    let x = t % ctl.vw; let s = t / ctl.vw;
    if (s >= nseg()) { return; }
    _ = col_walk(x, s, atomicLoad(&dens[in_at(s, x)]), atomicLoad(&dens[in_at(s, x) + 1u]), true);
}
