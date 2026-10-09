// Provenance (ADR 0059): one word beside each frame pixel saying what the look drew there, read back on demand
// (`live/provenance.rs`, which decodes it). Bits 0 to 3 the kind; 4 to 11 the depth in flats, (t + PROV_ZERO) * 50
// rounded, so the glass half a flat before the front is 0 and PROV_FAR is beyond the last flat (the sky, the
// background); 12 to 14 the flat its colour came from; 15 to 31 that flat's column. Shared by `relief.wgsl`'s module,
// which writes it only while `ctl.prov` is set, and `provdraw.wgsl`, which fits it to the screen as `draw.wgsl` fits
// the colours.
const P_NONE: u32 = 0u;
const P_SKY: u32 = 1u;
const P_BACKGROUND: u32 = 2u;
const P_FRONT: u32 = 3u;
const P_FRONT_WATER: u32 = 4u;
const P_GROUND: u32 = 5u;
const P_HEAP: u32 = 6u;
const P_SEA: u32 = 7u;
const P_SEABED: u32 = 8u;
const P_SPRAY: u32 = 9u;
const P_MENISCUS: u32 = 10u;
const P_CARD: u32 = 11u;
const P_THROUGH: u32 = 12u;
const P_CRACK: u32 = 13u;
const P_OTHER: u32 = 14u;
const PROV_ZERO: f32 = 0.5;
const PROV_STEPS: f32 = 50.0;
const PROV_FAR: u32 = 255u;

fn prov_word(kind: u32, t: f32, f: u32, col: u32) -> u32 {
    let q = u32(clamp(round((t + PROV_ZERO) * PROV_STEPS), 0.0, f32(PROV_FAR - 1u)));
    return (kind & 15u) | (q << 4u) | (min(f, 7u) << 12u) | (min(col, 0x1ffffu) << 15u);
}

fn prov_far(kind: u32, f: u32, col: u32) -> u32 {
    return (kind & 15u) | (PROV_FAR << 4u) | (min(f, 7u) << 12u) | (min(col, 0x1ffffu) << 15u);
}

// A front picture pixel by `view.wgsl`'s flags word and its terrain word: a grain or the box's terrain is matter, a
// drop is spray, the liquid under a surface is water.
fn prov_front(fl: u32, terrain: u32) -> u32 {
    if (((fl >> 8u) & 63u) != 0u || terrain != 0u) { return P_FRONT; }
    if ((fl & 8u) != 0u) { return P_SPRAY; }
    return select(P_FRONT, P_FRONT_WATER, (fl & 2u) != 0u);
}
