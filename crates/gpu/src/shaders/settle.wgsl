// Steady state and settle mode on the view (ADR 0111, pixel-game-4#269, #270), put after overlay.wgsl in the view's
// module. Water asleep laps: its particles stay frozen in the matter, and only where they splat moves, by a travelling
// wave along the surface under a pixel high, so the surface row shifts while nothing is simulated. A particle woken
// draws where it is, and the wave on it goes, a fraction of a pixel. And the settle overlay (`ctl.mode` 3) tints what
// is drawn by its state: on the full sim, settling (damped), asleep, or steady (a liquid asleep).
const LAP_ASLEEP: u32 = 0x80000000u;
const LAP_SETTLING: u32 = 0x40000000u;

// The lap's rise on particle p in view pixels: two waves against each other, so the surface never looks like a
// conveyor, at most `ctl.lap.x`. Zero for a grain, a particle awake, or with the lap off.
fn lap(p: Part) -> f32 {
    if (ctl.lap.w == 0.0 || (p.m & LAP_ASLEEP) == 0u || grain(mat(p))) { return 0.0; }
    let x = p.x.x / P.s;
    let k = ctl.lap.y;
    let w = ctl.lap.z;
    let t = ctl.clock;
    return clamp(ctl.lap.x, 0.0, 3.0) * (0.65 * sin(k * x - w * t) + 0.35 * sin(1.7 * k * x + 1.3 * w * t + 1.1));
}

// The settle overlay's tint for drawn particle k (0-based): red on the full sim, amber settling, grey asleep, blue
// steady.
fn settle_colour(k: u32) -> vec3<f32> {
    let m = parts[k].m;
    if ((m & LAP_ASLEEP) != 0u) {
        return select(vec3<f32>(0.15, 0.45, 0.95), vec3<f32>(0.55, 0.55, 0.58), grain(m & 0xffffu));
    }
    return select(vec3<f32>(0.9, 0.15, 0.1), vec3<f32>(0.95, 0.65, 0.1), (m & LAP_SETTLING) != 0u);
}
