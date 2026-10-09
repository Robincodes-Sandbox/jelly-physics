// The landscape between the flats (ADR 0050), for `relief.wgsl`: the ground and the water anywhere in the depth, from
// `surface.wgsl`'s columns. The ground is two parts: the broad shape, each flat's opening mixed from one flat into the
// next, and the heaps on it, cones at the angle of repose round what each flat holds over its shape, the higher of the
// two flats' where they meet. A pile poured at the front is a mound at the front, one poured at the back a mound at the
// back. The water is a level of its own: each flat's sea mixed into the next, or run down to the next one's ground
// where that flat has none, so a shore is where the ground rises through it.

// The front flat is the middle of a slab: the march starts FORE of a flat nearer, at the glass, with no perspective
// over it.
const FORE: f32 = 0.5;
// A liquid's waves over its level fall away in depth at this slope: a crest lasts a little way into the depth.
const WAVE: f32 = 0.25;
// A wave up to CREST_PX over the level is a ripple that runs through the flat's depth; a taller one is a jet or a
// breaking crest, narrow in depth as it is in x: it reaches CREST_PX / its height of a flat, at least CREST_MIN.
const CREST_PX: f32 = 8.0;
const CREST_MIN: f32 = 0.12;
// No surface: far below any row.
const BARE: f32 = -1e6;

// Flat f's column under frame x at depth t, the edge column past its sides. A world column narrows toward the middle
// by the flats' ratio a flat back, smoothly in between, so what runs back in depth meets at the vanishing point, and
// two flats are mixed column by world column.
fn column(f: u32, t: f32, x: f32) -> u32 {
    let q = ctl.fl[f];
    let cx = 0.5 * f32(ctl.vw);
    let lx = cx + (x - cx - q.y) / (q.x * pow(ctl.cam[1].w, max(t, 0.0) - f32(f)));
    return f * ctl.vw + u32(clamp(lx, 0.0, f32(ctl.vw - 1u)));
}

// One flat's part at frame x, depth t, d flats of depth from it, in frame rows: its ground's shape, the highest heap
// standing there and the column it stands on, and its water's level with its waves (BARE without).
struct Side { open: f32, heap: f32, src: u32, water: f32, ok: bool }

fn side(f: u32, t: f32, x: f32, d: f32) -> Side {
    let q = ctl.fl[f];
    let i = column(f, t, x);
    let b = WORDS * i;
    if (surf[b] == 0u) { return Side(BARE, 0.0, i, BARE, false); }
    let s = clamp(d, 0.0, 1.0) * f32(SLICES - 1u);
    let s0 = min(u32(s), SLICES - 2u);
    let u = s - f32(s0);
    let h = mix(bitcast<f32>(surf[b + HEAPS + 2u * s0]), bitcast<f32>(surf[b + HEAPS + 2u * s0 + 2u]), u);
    let src = surf[b + HEAPS + 2u * select(s0, s0 + 1u, u > 0.5) + 1u];
    var water = BARE;
    let level = bitcast<f32>(surf[b + 2u]);
    if (level >= 0.0) {
        var e = 0.0;
        if ((surf[b + 1u] & LIQUID_TOP) != 0u) {
            let a = f32(surf[b]) - level;
            let dz = ctl.cam[1].z * pow(ctl.cam[1].w, f32(f)) / q.x;
            let reach = clamp(CREST_PX / max(abs(a), 1.0), CREST_MIN, 1.0);
            e = sign(a) * max(abs(a) - WAVE * d * dz, 0.0) * max(1.0 - d / reach, 0.0);
        }
        water = q.z + q.x * (level + e);
    }
    return Side(q.z + q.x * bitcast<f32>(surf[b + 7u]), q.x * h, src, water, true);
}

// The landscape at depth t (0 the front, k flat k) under frame x: the ground's row, the water's (BARE without), the
// flat and column the ground's colour comes from, and whether that is a heap's.
struct Ground { g: f32, w: f32, f: u32, src: u32, heaped: bool }

fn one(a: Side, f: u32) -> Ground {
    if (!a.ok) { return Ground(BARE, BARE, f, a.src, false); }
    return Ground(a.open + a.heap, a.water, f, a.src, a.heap > 0.5);
}

fn ground(t: f32, x: f32) -> Ground {
    let last = min(ctl.nflat, 5u) - 1u;
    if (t <= 0.0) { return one(side(0u, 0.0, x, -t), 0u); }
    if (t >= f32(last)) { return one(side(last, f32(last), x, 0.0), last); }
    let f = u32(t);
    let u = t - f32(f);
    let a = side(f, t, x, u);
    let b = side(f + 1u, t, x, 1.0 - u);
    if (!a.ok) { return one(b, f + 1u); }
    if (!b.ok) { return one(a, f); }
    var w = BARE;
    if (a.water != BARE && b.water != BARE) {
        w = mix(a.water, b.water, u);
    } else if (a.water != BARE) {
        w = mix(a.water, b.open, u);
    } else if (b.water != BARE) {
        w = mix(a.open, b.water, u);
    }
    let further = b.heap > a.heap;
    let heap = max(a.heap, b.heap);
    return Ground(mix(a.open, b.open, u) + heap, w, select(f, f + 1u, further), select(a.src, b.src, further), heap > 0.5);
}

// The surface: the water where it stands over the ground, else the ground.
fn height(t: f32, x: f32) -> f32 {
    let g = ground(t, x);
    return max(g.g, g.w);
}

fn wet(g: Ground) -> bool { return g.w > g.g + 0.5; }
