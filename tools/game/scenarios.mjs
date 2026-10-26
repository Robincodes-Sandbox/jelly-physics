// The game harness's scenarios (pixel-game-4#9): an input plan for public/demo/drive.js, the regions the recorder
// watches, where the filmstrip looks, and the measures taken from the dump. Bands live in data/game-bands.toml.
// The world (408 by 224 px at 1.5 cm): spawn x 122 on sod, the bunker x 57 to 115, a loose sand heap at x 196, the
// pool x 228 to 294, a timber post at 327, a brick wall at 351.
import * as m from './measure.mjs';

const G = 9.81;
const pxm = (d) => d.meta.pixel_m;
const sec = (d, ticks) => ticks * d.meta.tick_s;
const tplay = (d) => d.channels.tick.map((t) => sec(d, t - d.meta.from));
const plot = (d, label, unit, y, x = tplay(d)) => ({ label, unit, x: m.thin(x), y: m.thin(y) });
const region = (d, k, f) => { const r = d.regions[k]; return r ? plot(d, `${k} ${f}`, f === 'vmax' ? 'm/s' : '', r[f], tplay(d).slice(r.from)) : null; };

const SETTLE = { vmax: 0.05, moving: 3 };
const settleOf = (d, k, t) => m.settle(d, k, t, SETTLE.vmax, SETTLE.moving);

// The character's own channels: empty for the stick figure, measured once the IK character fills them.
function characterMeasures(d) {
  const out = { foot_slide_px: null, joint_rate_max: null };
  if (d.feet.length >= 4) {
    const [lx, ly] = d.feet;
    let slide = 0, n = 0;
    for (let i = 1; i < lx.length; i++) if (Math.abs(ly[i] - ly[i - 1]) < 0.5 && m.ch(d, 'ground')[i]) { slide += Math.abs(lx[i] - lx[i - 1]); n++; }
    out.foot_slide_px = n ? slide / n : null;
  }
  if (d.joints.length) {
    out.joint_rate_max = m.max(d.joints.flatMap((a) => a.slice(1).map((v, i) => Math.abs(v - a[i]) / d.meta.tick_s)));
  }
  return out;
}

const walk = {
  about: 'stand 0.5 s, walk right 0.6 s, let go: steady speed, the run-up, the stop, contact on uneven sod',
  plan: [[0, 'aim', 'ground', 60], [30, 'shot', 'start'], [30, 'key', 'd', true], [50, 'shot', 'walking'], [66, 'key', 'd', false], [130, 'shot', 'stopped'], [131, 'end']],
  focus: [['ground', 30], 160, 60],
  measure(d) {
    const v = m.speedX(d), stand = m.span(d, 10, 30), go = m.span(d, 30, 66), steady = m.span(d, 45, 66);
    const vs = m.mean(steady.map((i) => v[i]));
    const reach = go.find((i) => v[i] >= 0.9 * vs);
    const rel = m.span(d, 66, 131), x = m.ch(d, 'fig_x'), y = m.ch(d, 'fig_y');
    return {
      stand_jitter_px: m.max(stand.map((i) => y[i])) - m.min(stand.map((i) => y[i])),
      steady_speed: vs * pxm(d),
      accel_ms: reach === undefined ? null : sec(d, m.playTick(d, reach) - 30) * 1000,
      stop_m: (x[rel.at(-1)] - x[rel[0]]) * pxm(d),
      ground_toggles_per_s: m.toggles(d, go) / sec(d, 36),
      ...characterMeasures(d),
    };
  },
  plots: (d) => [plot(d, 'x', 'px', m.ch(d, 'fig_x')), plot(d, 'speed', 'px/s', m.speedX(d)), plot(d, 'y', 'px', m.ch(d, 'fig_y')), plot(d, 'ground', '', m.ch(d, 'ground'))],
};

const jump = {
  about: 'stand, Space for two ticks: apex against v^2/2g, airtime against 2v/g, the landing',
  plan: [[0, 'aim', 'ground', 60], [30, 'key', ' ', true], [32, 'key', ' ', false], [52, 'shot', 'apex'], [130, 'end']],
  focus: [['ground', 0], 80, 80],
  measure(d) {
    const y = m.ch(d, 'fig_y'), g = m.ch(d, 'ground'), air = m.span(d, 30, 130);
    const y0 = y[m.span(d, 25, 30).at(-1)];
    const off = air.find((i) => !g[i]), on = off === undefined ? undefined : air.find((i) => i > off && g[i]);
    // The take-off speed of the parabola through the samples: the first tick's rise over dt, plus the g dt / 2 that
    // tick's gravity took from it. The integrator's own lag is then in the speed, and the law is the trajectory's.
    const dt = d.meta.tick_s, v0 = off === undefined ? 0 : ((y[off] - y0) / dt) * pxm(d) + (G * dt) / 2;
    const apex = (m.max(air.map((i) => y[i])) - y0) * pxm(d), airtime = on === undefined ? null : sec(d, m.playTick(d, on) - m.playTick(d, off) + 1);
    return {
      takeoff_m_s: v0, apex_m: apex, apex_ratio: apex / ((v0 * v0) / (2 * G)),
      airtime_s: airtime, airtime_ratio: airtime === null ? null : airtime / ((2 * v0) / G),
      land_error_px: on === undefined ? null : Math.abs(y[air.at(-1)] - y0),
    };
  },
  plots: (d) => [plot(d, 'y', 'px', m.ch(d, 'fig_y')), plot(d, 'vy', 'px/s', m.ch(d, 'fig_vy')), plot(d, 'ground', '', m.ch(d, 'ground'))],
};

// A ramp of 1 px every 2 px (27 degrees) from 12 px ahead, a plateau, a 3 px step, then a 4 px one.
const RAMP = [12, 32], STEP3 = 42, STEP4 = 52;
const slopeStep = {
  about: 'a 27 degree ramp, a 3 px step that should be climbed, a 4 px step that should stop the walk',
  plan: [
    [0, 'aim', 'ground', 80],
    ...Array.from({ length: 10 }, (_, k) => [1, 'block', 'rock', RAMP[0] + 2 * k, RAMP[0] + 2 * k + 2, k + 1]),
    [1, 'block', 'rock', RAMP[1], STEP3, 10], [1, 'block', 'rock', STEP3, STEP4, 13], [1, 'block', 'rock', STEP4, STEP4 + 12, 17],
    [20, 'shot', 'built'], [20, 'key', 'd', true], [140, 'key', 'd', false], [150, 'shot', 'end'], [151, 'end'],
  ],
  focus: [['ground', 35], 120, 50],
  measure(d) {
    const x = m.ch(d, 'fig_x'), y = m.ch(d, 'fig_y'), vx = m.ch(d, 'fig_vx'), g = m.ch(d, 'ground'), v = m.speedX(d), x0 = x[0];
    const where = (a, b) => x.map((_, i) => i).filter((i) => x[i] >= x0 + a && x[i] < x0 + b && m.playTick(d, i) > 20);
    const ramp = where(RAMP[0], RAMP[1]), plateau = where(STEP3 - 8, STEP3 - 2), top = where(STEP3 + 2, STEP4 - 1);
    const med = (idx) => m.quantile(idx.map((i) => y[i]), 0.5);
    return {
      ramp_speed_ratio: ramp.length ? m.mean(ramp.map((i) => v[i])) / m.mean(ramp.map((i) => Math.abs(vx[i]))) : null,
      ramp_ground_share: ramp.length ? m.mean(ramp.map((i) => g[i])) : null,
      step3_climbed_px: plateau.length && top.length ? med(top) - med(plateau) : null,
      step4_blocked: x.at(-1) < x0 + STEP4 ? 1 : 0,
    };
  },
  plots: (d) => [plot(d, 'x', 'px', m.ch(d, 'fig_x')), plot(d, 'y', 'px', m.ch(d, 'fig_y')), plot(d, 'speed', 'px/s', m.speedX(d)), plot(d, 'ground', '', m.ch(d, 'ground'))],
};

const fireRecoil = {
  about: 'the rifle held 2 s at the ground ahead: rate, recoil per shot, drift, flash latency, shake',
  plan: [[0, 'gun', 'rifle'], [0, 'aim', 'ground', 40], [30, 'fire', true], [42, 'shot', 'firing'], [150, 'fire', false], [210, 'end']],
  focus: [['ground', 20], 100, 60],
  measure(d) {
    const s = d.events.shots, x = m.ch(d, 'fig_x'), shake = m.ch(d, 'shake'), burst = m.span(d, 30, 150);
    const after = (t, k) => x[m.at(d, t + k)] ?? x.at(-1);
    const peak = m.max(burst.map((i) => shake[i]));
    let half = null;
    if (peak > 0) {
      const ip = burst.find((i) => shake[i] === peak), j = burst.find((i) => i > ip && shake[i] <= peak / 2);
      half = j === undefined ? null : sec(d, m.playTick(d, j) - m.playTick(d, ip)) * 1000;
    }
    return {
      shots: s.length,
      rate_hz: s.length > 1 ? (s.length - 1) / sec(d, s.at(-1).tick - s[0].tick) : null,
      impulse_Ns: m.mean(s.map((e) => e.impulse)),
      recoil_px_per_shot: s.length ? m.mean(s.map((e) => Math.abs(after(e.tick, 3) - after(e.tick, 0)))) : null,
      drift_px: Math.abs(x[burst.at(-1)] - x[burst[0]]),
      flash_latency_ticks: d.events.flashes.length ? m.max(d.events.flashes.map((f) => f.drawn - f.born)) : null,
      shake_px: peak,
      shake_halflife_ms: half,
    };
  },
  plots: (d) => [plot(d, 'x', 'px', m.ch(d, 'fig_x')), plot(d, 'shake', 'px', m.ch(d, 'shake')), plot(d, 'shots', '', m.ch(d, 'shots'))],
};

// Crater, ejecta, landing, mass and settling around a blast: shared by the blast scenarios.
function blastMeasures(d, k, rect, nadeTick) {
  const bl = d.events.blasts[0], from = bl ? bl.tick : null;
  const c = m.crater(d, 'before', 'after', rect) ?? {};
  const t = from === null ? null : from - d.meta.from;
  const near = [bl?.x - 1 / pxm(d) / 2, bl?.y - 1 / pxm(d) / 2, bl?.x + 1 / pxm(d) / 2, bl?.y + 1 / pxm(d) / 2];
  const e = from === null ? { count: 0 } : m.ejecta(d, from, near);
  const ms = m.mass(d, 'before', 'after');
  const st = t === null ? null : settleOf(d, k, t);
  const r = d.regions[k];
  return {
    blast_tick: t ?? nadeTick,
    crater_area_m2: c.area_m2 ?? null, circularity: c.circularity ?? null, depth_width: c.depth_width ?? null,
    crater_pieces: c.pieces ?? null, crater_largest: c.largest ?? null,
    debris: e.count, debris_all: from === null ? 0 : m.ejecta(d, from).count,
    ejecta_p50: e.p50 ?? null, ejecta_p90: e.p90 ?? null, ejecta_max: e.max ?? null,
    flight_peak_m_s: t === null ? null : m.flight(d, k, t),
    landed_1m: bl ? m.landedWithin(d, 'before', 'after', [bl.x, bl.y], 1 / pxm(d), from) : null,
    settle_s: st, end_vmax: r ? r.vmax.at(-1) : null, end_moving: r ? r.moving.at(-1) : null,
    mass_error_px: ms.error_px, mass_error_share: ms.error_share, broken_px: ms.broken_px,
    _crater: c.mask, _speeds: e.speeds,
  };
}
const blastPlots = (d, k) => [region(d, k, 'vmax'), region(d, k, 'moving'), plot(d, 'particles', '', m.ch(d, 'particles')), plot(d, 'substeps', '', m.ch(d, 'substeps'))].filter(Boolean);

const blastWall = {
  about: 'the rifle 1.5 s at the bunker, then a grenade set off against its face: cells per round, the hole, the mass',
  plan: [
    [0, 'gun', 'rifle'], [0, 'aim', 'bunker'], [0, 'region', 'wall', 'bunker', 40], [10, 'snap', 'before'],
    [20, 'fire', true], [110, 'fire', false], [130, 'mark', 'nade'], [130, 'nade', 'bunker', 3, 0.02],
    [134, 'shot', 'blast'], [160, 'shot', 'after'], [370, 'snap', 'after'], [372, 'shot', 'rest'], [375, 'end'],
  ],
  focus: ['bunker', 120, 70],
  measure(d) {
    const [x, y] = [d.regions.wall.rect[0] + 40, d.regions.wall.rect[1] + 40];
    const rifle = d.events.impacts.filter((e) => e.tick - d.meta.from < 130), shots = d.events.shots.length;
    return {
      rifle_cells_per_shot: shots ? rifle.reduce((s, e) => s + e.chips, 0) / shots : null,
      ...blastMeasures(d, 'wall', [x - 45, y - 40, x + 10, y + 40], 130),
    };
  },
  plots: (d) => blastPlots(d, 'wall'),
};

const BLAST_X = 150;
const blastGround = {
  about: 'a grenade set off on the sod at x 150, the figure away: crater shape, ejecta, where the debris lands, settling',
  plan: [
    [0, 'place', 'groundAt', 20], [0, 'region', 'debris', ['groundAt', BLAST_X], 50], [5, 'snap', 'before'],
    [10, 'mark', 'nade'], [10, 'nade', 'groundAt', BLAST_X, 0.03], [14, 'shot', 'blast'], [24, 'shot', 'burst'],
    [60, 'shot', 'fly'], [250, 'snap', 'after'], [252, 'shot', 'rest'], [255, 'end'],
  ],
  focus: [['groundAt', BLAST_X], 140, 70],
  measure(d) {
    const [x0, y0, x1] = d.regions.debris.rect;
    return blastMeasures(d, 'debris', [x0, y0 + 10, x1, y0 + 70], 10);
  },
  plots: (d) => [...blastPlots(d, 'debris')],
};

// Robin's report (#10): blasting a wall, the pixels stay active and jiggle. Two seconds of rifle and three grenades
// against the bunker, then 8 s; the region's settling and every grain in the world still moving at the end.
const settle = {
  about: 'the rifle 2 s and three grenades at the bunker, then 8 s: the time until the debris lies still (pixel-game-4#10)',
  plan: [
    [0, 'gun', 'rifle'], [0, 'aim', 'bunker'], [0, 'region', 'wall', 'bunker', 60], [5, 'snap', 'before'], [10, 'fire', true],
    [130, 'fire', false], [130, 'nade', 'bunker', 3, 0.02], [150, 'nade', 'bunker', 3, 0.02], [170, 'nade', 'bunker', 3, 0.02],
    [174, 'shot', 'blast'], [410, 'shot', 'four'], [650, 'snap', 'after'], [652, 'shot', 'eight'], [655, 'end'],
  ],
  focus: ['bunker', 120, 70],
  measure(d) {
    const b = blastMeasures(d, 'wall', d.regions.wall.rect, 130), last = d.events.blasts.at(-1);
    const grains = m.parts(d, 'after').filter((p) => m.family(d, p[4]) === 'granular');
    return {
      settle_s: last ? settleOf(d, 'wall', last.tick - d.meta.from) : null, end_vmax: b.end_vmax, end_moving: b.end_moving,
      grains_moving_end: grains.filter((p) => Math.hypot(p[2], p[3]) > SETTLE.vmax).length,
      debris: b.debris_all, mass_error_share: b.mass_error_share,
    };
  },
  plots: (d) => blastPlots(d, 'wall'),
};

const pool = {
  about: 'the rifle 2.5 s into the pool from its bank: splash speed and height, the water kept',
  plan: [
    [0, 'place', 'groundAt', 216, 120], [0, 'gun', 'rifle'], [0, 'aim', 'pool'], [0, 'region', 'pool', 'pool', 40], [5, 'snap', 'before'],
    [20, 'fire', true], [60, 'shot', 'splash'], [170, 'fire', false], [350, 'snap', 'after'], [352, 'shot', 'rest'], [355, 'end'],
  ],
  focus: ['pool', 120, 60],
  measure(d) {
    const r = d.regions.pool, w = m.matId(d, 'water');
    const water = (lab) => m.parts(d, lab).filter((p) => p[4] === w).length;
    return {
      water_peak_m_s: m.max(r.vmax),
      splash_px: m.max(r.ymax) - r.ymax[0],
      water_kept: water('after') / water('before'),
      settle_s: settleOf(d, 'pool', 170),
    };
  },
  plots: (d) => [region(d, 'pool', 'vmax'), region(d, 'pool', 'ymax'), region(d, 'pool', 'moving')],
};

const mass = {
  about: 'rifle at the ground, shotgun at the bunker, a grenade on the sod, 3 s rest: every broken pixel accounted',
  plan: [
    [0, 'region', 'all', ['xy', 204, 112], 300], [5, 'snap', 'before'], [5, 'gun', 'rifle'], [5, 'aim', 'ground', 40],
    [10, 'fire', true], [100, 'fire', false], [101, 'gun', 'shotgun'], [101, 'aim', 'bunker'], [110, 'fire', true],
    [200, 'fire', false], [205, 'nade', 'groundAt', BLAST_X, 0.03], [400, 'snap', 'after'], [402, 'shot', 'rest'], [405, 'end'],
  ],
  focus: [['xy', 130, 80], 200, 90],
  measure(d) {
    const ms = m.mass(d, 'before', 'after'), chips = d.events.chips.length;
    return { broken_px: ms.broken_px, gained: ms.gained, mass_error_px: ms.error_px, mass_error_share: ms.error_share, chips_unplaced: chips - ms.gained };
  },
  plots: (d) => [plot(d, 'particles', '', m.ch(d, 'particles')), region(d, 'all', 'moving'), plot(d, 'vmax', 'm/s', m.ch(d, 'vmax'))].filter(Boolean),
};

export const SCENARIOS = { walk, jump, 'slope-step': slopeStep, 'fire-recoil': fireRecoil, 'blast-wall': blastWall, 'blast-ground': blastGround, settle, pool, mass };
export { SETTLE };
