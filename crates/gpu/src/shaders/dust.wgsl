// #179: existing mineral matter becomes suspended dust in the scatter's integer mass units. A material quota
// marks complete parcels; no mass is added for the visual. Deposition is owned surface dust, in64-bit counters.
struct DustPart { x: vec2<f32>, v: vec2<f32>, cu: vec2<f32>, cv: vec2<f32>, m: u32, d: f32, b: u32, r: u32 }
@group(0) @binding(9) var<storage, read_write> dust_parts: array<DustPart>;
struct DustState { h: f32, w: u32, s: u32, q: i32 }
@group(0) @binding(10) var<storage, read_write> dust_state: array<DustState>;
const DUST: u32 = 5u;
// Invariant: carried content never exceeds this, leaving signed arithmetic headroom for four face exchanges.
const DUST_CAP: i32 = 268435456;
const DUST_RETRIES: u32 = 32u;
const DUST_IN_LO: u32 = 11u;
const DUST_IN_HI: u32 = 12u;
const DUST_REFUSED: u32 = 13u;
const DUST_READY: u32 = 6u; // FINE|IMPACT; r is shared with granular_contact.wgsl.

fn dust_tally(low: u32, high: u32, units: u32) {
    let was = bitcast<u32>(atomicAdd(&q[tl(low)], bitcast<i32>(units)));
    if (was + units < was) { atomicAdd(&q[tl(high)], 1); }
}
fn dust_deposit(c: u32, units: u32) {
    let was = bitcast<u32>(atomicAdd(&q[qi(0u, 7u, c)], bitcast<i32>(units)));
    if (was + units < was) { atomicAdd(&q[qi(0u, 8u, c)], 1); }
}
// A shared face is evaluated identically from both sides. Each face may spend at most a quarter of its donor
// and a quarter of its receiver's free capacity: all four exchanges keep content in[0,CAP] exactly.
fn dust_flux(a: i32, b: i32, want: i32) -> i32 {
    if (want >= 0) { return min(want, min(a / 4, (DUST_CAP - b) / 4)); }
    return -min(-want, min(b / 4, (DUST_CAP - a) / 4));
}

@compute @workgroup_size(256)
fn dust_release(@builtin(global_invocation_id) id: vec3<u32>) {
    let k = idx(id);
    if (k >= P.np) { return; }
    var p = dust_parts[k];
    if (p.b != 0u || (p.r & DUST_READY) != DUST_READY || p.x.y < 0.0 || in_band(p.x)) { return; }
    let g = vec2<i32>(floor((p.x - vec2<f32>(P.ox, P.oy)) / hdr.side));
    if (!inside(g.x,g.y)) { return; }
    var c = at(g.x,g.y);
    if (blk[c] != 0u) {
        c = drain(g.x,g.y);
        if (c == NONE) { atomicAdd(&q[tl(DUST_REFUSED)], 1); return; }
    }
    let units_f = round((1.0 + p.d) * FX);
    if (!(units_f > 0.0 && units_f <= f32(DUST_CAP))) { atomicAdd(&q[tl(DUST_REFUSED)], 1); return; }
    let units = i32(units_f);
    let slot = qi(2u, DUST, c);
    let present = ld(0u, DUST, c);
    var have = atomicLoad(&q[slot]);
    for (var attempt = 0u; attempt < DUST_RETRIES; attempt++) {
        if (have > DUST_CAP - present - units) { break; }
        let got = atomicCompareExchangeWeak(&q[slot], have, have + units);
        if (got.exchanged) {
            // The exact ownership transfer: leave_count compacts the retired parcel later this tick.
            let heat = i32(round((dust_state[k].h + 0.5 * dot(p.v, p.v)) * units_f * hdr.dust_unit_kg / hdr.hu));
            atomicAdd(&q[qi(2u, HEAT, c)], heat);
            p.x.y = -1.0;
            dust_parts[k] = p;
            dust_tally(DUST_IN_LO, DUST_IN_HI, u32(units));
            return;
        }
        have = got.old_value;
    }
    atomicAdd(&q[tl(DUST_REFUSED)], 1);
}
