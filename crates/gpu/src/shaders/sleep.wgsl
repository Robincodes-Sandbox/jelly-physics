// Sleep on the GPU (ADR 0050 stage B, ADR 0019's law): settled matter stays particles, frozen, and the cells holding it
// are handed to the grid as solid (`rest`, which classify reads beside the terrain's), so `mark` drops its tiles and
// the solves, friction and viscosity over it cost nothing. Three kernels a tick, after the heat and before the crossing and the leavers:
// `still` over the particles, `decide` and `commit` over 8 px regions (4 by 4 cells). Only atomic sums, mins and ors
// cross threads, and each region's decision reads only what the pass before wrote: deterministic per device.
//
// Stillness is judged per region, not per particle (ADR 0050 stage B as built): its particles' mean drift under the
// still speed and none faster than wake, for settle ticks running. The GPU's liquid at rest carries a solver residual
// of a few px/s per particle (p90 1.6 to 2.5 px/s in the island's sea, while each moves under a pixel a second), which
// ADR 0019's per-particle test would never pass; over a region it averages out, and a coherent slow flow does not.
// The drift is how the particle moves, not its velocity (ADR 0071): the trend of its position, smoothed twice over a
// fifth of the settle window (Brown's double exponential smoothing). A grain at a cell's edge that takes a substep of
// gravity and is put back by the overfill correction carries 3 to 5 px/s in `v` while it moves under 0.1 px in half a
// second; matter the correction spreads moves with no `v` at all. A steady slide reads its own speed in the drift, 96
// percent of it by the window's end; a jitter of amplitude A reads about A over the time constant.
//
// A particle's sleep is bit 31 of its material word (ASLEEP), which the leavers, the crossing and the pour carry with
// it; bits 24 to 30 stay zero. A spawned particle starts awake, and a change of form clears the byte (heat.wgsl),
// which wakes its region as an arrival. The substep skips a particle that is ASLEEP in a `rest` cell (common.wgsl
// `frozen`): a region freed by `commit` moves from the next substep, before `still` has cleared its particles' bits.
struct Part { x: vec2<f32>, v: vec2<f32>, cu: vec2<f32>, cv: vec2<f32>, m: u32, d: f32 }
@group(0) @binding(2) var<storage, read_write> parts: array<Part>;
// Per region RW words: FLAGS (bit 0 asleep, bit 1 fell asleep last tick), RUN (ticks still running), POP (its particles
// this tick), REQ (a wake asked for), HELD (POP when it fell asleep), NEXT (decide's verdict for commit: bit 0 asleep,
// bit 1 still this tick), SVX and SVY (its awake particles' drifts summed, fixed point).
@group(0) @binding(3) var<storage, read_write> reg: array<atomic<u32>>;
// Per cell: 1 where a sleeping region holds matter.
@group(0) @binding(4) var<storage, read_write> rest: array<u32>;
// Particles per cell from the last substep's scatter, sleepers included (p2g.wgsl).
@group(0) @binding(5) var<storage, read_write> count: array<u32>;
// Rectangles in metres that wake what they touch this tick (ground edits, bodies that moved, the heat tool): [0].x the
// count, then the rectangles x0, y0, x1, y1.
@group(0) @binding(6) var<storage, read_write> wake: array<vec4<f32>>;
// Per particle, metres: its position smoothed once (xy) and twice (zw), as `still` last left them. A particle faster
// than wake, asleep, or further than REACH pixels from its smoothed position starts again from where it is: that last
// is a slot another particle has taken (a spawn, a leaver's hole filled) or a teleport. Slots start not finite
// (sleep.rs), so a first use starts fresh too.
@group(0) @binding(7) var<storage, read_write> track: array<vec4<f32>>;

// cfg: nx, ny the grid's cells; n the regions; a the still speed and b the wake speed squared (f32 bits, m/s and
// m^2/s^2); c the still ticks that settle; d the margin in pixels (bits 0 to 7) and the ticks a second (from bit 8);
// e the regions across.
const RW: u32 = 8u;
const FLAGS: u32 = 0u;
const RUN: u32 = 1u;
const POP: u32 = 2u;
const REQ: u32 = 3u;
const HELD: u32 = 4u;
const NEXT: u32 = 5u;
const SVX: u32 = 6u;
const SVY: u32 = 7u;
const ASLEEP: u32 = 0x80000000u;
const JUST: u32 = 2u;
// A region's side in cells and in pixels.
const RC: u32 = 4u;
const RP: i32 = 8;
const WAKE_RECTS: u32 = 64u;
// The furthest a fast particle wakes, pixels: two regions.
const REACH: i32 = 16;
// Drift sums in px/s times VFX, each particle's held within VCAP px/s (one faster has asked for a wake anyway): a
// region of 8 by 8 px holds a few hundred particles at most, far inside an i32.
const VFX: f32 = 4096.0;
const VCAP: f32 = 64.0;
const RUN_MAX: u32 = 1000000u;
// The drift's time constant is the settle window over WINDOW_SHARE ticks, held at TAU_MIN at least: from rest the
// trend reaches 1 - 6 e^-5, 96 percent, of a steady speed inside the window, so a slow slide fails before it ends.
const WINDOW_SHARE: f32 = 5.0;
const TAU_MIN: f32 = 2.0;

fn regions_down() -> u32 { return cfg.n / cfg.e; }
fn at(rx: i32, ry: i32) -> u32 { return (u32(ry) * cfg.e + u32(rx)) * RW; }
fn inside(rx: i32, ry: i32) -> bool { return rx >= 0 && ry >= 0 && rx < i32(cfg.e) && ry < i32(regions_down()); }
fn asleep_at(o: u32) -> bool { return (atomicLoad(&reg[o + FLAGS]) & 1u) != 0u; }
// Whether the region under (rx, ry) is awake with matter in it, as last tick left it: what it carries is not carried.
fn unsupported(rx: i32, ry: i32) -> bool {
    if (ry == 0) { return false; }
    let o = at(rx, ry - 1);
    return !asleep_at(o) && atomicLoad(&reg[o + POP]) > 0u;
}

// The particle's pixel in the box, held inside it.
fn pixel(x: vec2<f32>) -> vec2<i32> {
    let p = vec2<i32>(floor((x - vec2<f32>(P.ox, P.oy)) / P.s));
    return clamp(p, vec2<i32>(0), vec2<i32>(2 * i32(P.nx) - 1, 2 * i32(P.ny) - 1));
}

@compute @workgroup_size(256)
fn still(@builtin(global_invocation_id) id: vec3<u32>) {
    let k = idx(id);
    if (k >= P.np) { return; }
    let p = parts[k];
    // Taken by the crossing (y below zero) or out of the box: a leaver, gone this tick.
    let g = (p.x - vec2<f32>(P.ox, P.oy)) / P.h;
    if (!(p.x.y >= 0.0 && all(g >= vec2<f32>(0.0)) && all(g < vec2<f32>(f32(P.nx), f32(P.ny))))) { return; }
    let px = pixel(p.x);
    let r = at(px.x / RP, px.y / RP);
    let flags = atomicLoad(&reg[r + FLAGS]);
    atomicAdd(&reg[r + POP], 1u);
    let v2 = dot(p.v, p.v);
    // Fast, or not finite: every region it could reach within two ticks, and the margin past that, wakes, its own too,
    // so a surge finds the matter ahead of it awake rather than solid. The reach is held within REACH pixels (five by
    // five regions at most); a particle faster than REACH a tick is past any matter at rest's speed.
    if (!(v2 <= bitcast<f32>(cfg.b))) {
        let ticks = f32(max(cfg.d >> 8u, 1u));
        let reach = i32(min(f32(cfg.d & 255u) + 2.0 * sqrt(select(f32(REACH * REACH), v2, v2 == v2)) / P.s / ticks, f32(REACH)));
        let lo = max((px - vec2<i32>(reach)) / RP, vec2<i32>(0));
        let hi = min((px + vec2<i32>(reach)) / RP, vec2<i32>(i32(cfg.e) - 1, i32(regions_down()) - 1));
        for (var dy = 0; dy <= 4 && lo.y + dy <= hi.y; dy++) {
            for (var dx = 0; dx <= 4 && lo.x + dx <= hi.x; dx++) { atomicOr(&reg[at(lo.x + dx, lo.y + dy) + REQ], 1u); }
        }
    }
    let asleep = (p.m & ASLEEP) != 0u;
    // The drift: each smoothing follows by 1/tau of its gap a tick, and the trend is (s1 - s2) / (tau - 1) a tick,
    // exact for a steady speed. Bounded: s1 within REACH pixels of the particle, s2 between them.
    let ticks = f32(max(cfg.d >> 8u, 1u));
    let tau = max(f32(cfg.c) / WINDOW_SHARE, TAU_MIN);
    let tr = track[k];
    let fresh = asleep || !(v2 <= bitcast<f32>(cfg.b)) || !(distance(tr.xy, p.x) <= f32(REACH) * P.s);
    let s1 = select(tr.xy + (p.x - tr.xy) / tau, p.x, fresh);
    let s2 = select(tr.zw + (s1 - tr.zw) / tau, p.x, fresh);
    track[k] = vec4<f32>(s1, s2);
    let drift = (s1 - s2) * ticks / (tau - 1.0);
    if ((flags & 1u) != 0u) {
        if (asleep) { return; }
        if ((flags & JUST) != 0u) {
            // Its region fell asleep last tick: it joins at rest.
            parts[k].v = vec2<f32>(0.0);
            parts[k].cu = vec2<f32>(0.0);
            parts[k].cv = vec2<f32>(0.0);
            parts[k].m = (p.m & 0x00ffffffu) | ASLEEP;
        } else {
            // An arrival: one moved in, spawned, or changed form.
            atomicOr(&reg[r + REQ], 1u);
        }
        return;
    }
    // Awake: its region woke and freed its cells, so it moves from rest, as ADR 0019's woken pixel starts.
    if (asleep) { parts[k].m = p.m & 0x00ffffffu; }
    let v = clamp(select(vec2<f32>(0.0), drift / P.s, v2 <= bitcast<f32>(cfg.b)), vec2<f32>(-VCAP), vec2<f32>(VCAP));
    atomicAdd(&reg[r + SVX], u32(i32(round(v.x * VFX))));
    atomicAdd(&reg[r + SVY], u32(i32(round(v.y * VFX))));
}

// Whether a wake rectangle, grown by the margin, touches the region's pixels.
fn hit(rx: i32, ry: i32) -> bool {
    let n = min(u32(max(wake[0].x, 0.0)), WAKE_RECTS);
    let m = f32(cfg.d & 255u) * P.s;
    let x0 = P.ox + f32(rx * RP) * P.s;
    let y0 = P.oy + f32(ry * RP) * P.s;
    let x1 = x0 + f32(RP) * P.s;
    let y1 = y0 + f32(RP) * P.s;
    for (var i = 0u; i < WAKE_RECTS && i < n; i++) {
        let w = wake[1u + i];
        if (w.x - m < x1 && w.z + m > x0 && w.y - m < y1 && w.w + m > y0) { return true; }
    }
    return false;
}

// A region is still this tick when it holds matter, nothing asked it to wake (no particle in or near it faster than
// wake), and its particles' mean drift is under the still speed. It settles once still for settle ticks running,
// with each of its 8 neighbours empty, asleep or still as long, so sleep grows inward from matter wholly at rest and
// never cuts a moving region off; and with the region under it asleep or empty: a sleeping region is solid to the grid
// and passes no weight down, so matter awake under it would lose its load (water pushed up into it, grains' friction
// bound gone). Sleep grows up from what carries it. An asleep one wakes on a request, a rectangle, a change in its
// particles (one taken by the crossing, the eraser or boiling, one arrived), matter awake under it, or a neighbour
// awake and moving.
// Whether the region at offset o is still this tick: matter in it, no wake asked, its awake particles' mean drift
// under the still speed. Reads only what `still` wrote, so every region's decision sees the same values.
fn still_at(o: u32) -> bool {
    let pop = atomicLoad(&reg[o + POP]);
    let mean = vec2<f32>(f32(bitcast<i32>(atomicLoad(&reg[o + SVX]))), f32(bitcast<i32>(atomicLoad(&reg[o + SVY])))) / (VFX * f32(max(pop, 1u)));
    let lim = bitcast<f32>(cfg.a) / P.s;
    return pop > 0u && atomicLoad(&reg[o + REQ]) == 0u && dot(mean, mean) < lim * lim;
}

@compute @workgroup_size(256)
fn decide(@builtin(global_invocation_id) id: vec3<u32>) {
    let q = idx(id);
    if (q >= cfg.n) { return; }
    let rx = i32(q % cfg.e);
    let ry = i32(q / cfg.e);
    let r = q * RW;
    let still_now = still_at(r);
    var next = asleep_at(r);
    if (next) {
        next = !(atomicLoad(&reg[r + REQ]) != 0u || atomicLoad(&reg[r + POP]) != atomicLoad(&reg[r + HELD]) || hit(rx, ry) || unsupported(rx, ry));
        // A neighbour awake and moving wakes it: a wave or a slide reaches matter at rest awake, not as a wall. The
        // wake runs a region a tick, 8 px, faster than any wave here.
        for (var dy = -1; dy <= 1 && next; dy++) {
            for (var dx = -1; dx <= 1; dx++) {
                if ((dx == 0 && dy == 0) || !inside(rx + dx, ry + dy)) { continue; }
                let o = at(rx + dx, ry + dy);
                if (!asleep_at(o) && atomicLoad(&reg[o + POP]) > 0u && !still_at(o)) { next = false; }
            }
        }
    } else if (still_now && atomicLoad(&reg[r + RUN]) + 1u >= cfg.c && !hit(rx, ry) && !unsupported(rx, ry)) {
        next = true;
        for (var dy = -1; dy <= 1; dy++) {
            for (var dx = -1; dx <= 1; dx++) {
                if ((dx == 0 && dy == 0) || !inside(rx + dx, ry + dy)) { continue; }
                let o = at(rx + dx, ry + dy);
                let ok = asleep_at(o) || atomicLoad(&reg[o + POP]) == 0u || atomicLoad(&reg[o + RUN]) + 1u >= cfg.c;
                next = next && ok;
            }
        }
    }
    atomicStore(&reg[r + NEXT], select(0u, 1u, next) | select(0u, 2u, still_now));
}

// The verdict taken: a region falling asleep keeps its count and marks its cells that hold matter; one waking clears
// them. Then the tick's sums start again.
@compute @workgroup_size(256)
fn commit(@builtin(global_invocation_id) id: vec3<u32>) {
    let q = idx(id);
    if (q >= cfg.n) { return; }
    let r = q * RW;
    let verdict = atomicLoad(&reg[r + NEXT]);
    let next = verdict & 1u;
    let was = atomicLoad(&reg[r + FLAGS]) & 1u;
    if (next != was) {
        if (next == 1u) { atomicStore(&reg[r + HELD], atomicLoad(&reg[r + POP])); }
        let i0 = (q % cfg.e) * RC;
        let j0 = (q / cfg.e) * RC;
        for (var b = 0u; b < RC; b++) {
            for (var a = 0u; a < RC; a++) {
                let i = i0 + a;
                let j = j0 + b;
                if (i >= cfg.nx || j >= cfg.ny) { continue; }
                let c = j * cfg.nx + i;
                rest[c] = select(0u, 1u, next == 1u && count[c] > 0u);
            }
        }
    }
    atomicStore(&reg[r + FLAGS], next | select(0u, JUST, next == 1u && was == 0u));
    let run = atomicLoad(&reg[r + RUN]);
    atomicStore(&reg[r + RUN], select(0u, min(run + 1u, RUN_MAX), (verdict & 2u) != 0u && next == 0u));
    atomicStore(&reg[r + POP], 0u);
    atomicStore(&reg[r + REQ], 0u);
    atomicStore(&reg[r + SVX], 0u);
    atomicStore(&reg[r + SVY], 0u);
}
