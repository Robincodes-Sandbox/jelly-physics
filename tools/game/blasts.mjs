// The harness's blast and matter scenarios (pixel-game-4#9): a grenade in the ground, one against the bunker, the
// rubble left to settle, rounds into the pool, and the mass ledger. What is judged is what a player sees: the hole
// and the heap, how high the debris goes and how long it is in the air, where it lands, and how soon the picture
// stops moving, counted in pixels that change on screen (film.mjs), not in solver speeds nobody can see.
import * as m from './measure.mjs';
import * as f from './film.mjs';

const G = 9.81;
const pxm = (d) => d.meta.pixel_m;
const { plot } = m;
const BLAST_X = 150;

// The hole, the throw, the landing and the stillness around the first blast, from the film of region `k`.
// `late` is the window, play ticks, whose changed pixels a second say whether the rest is still.
function blastMeasures(d, k, rect, late) {
  const bl = d.events.blasts[0], t = bl ? bl.tick - d.meta.from : null, fm = f.film(d, k);
  const c = m.crater(d, 'before', 'after', rect) ?? {};
  const fl = fm && t !== null ? f.flight(fm, t) : null;
  const throwM = fl ? fl.peak_px * pxm(d) : null, airS = fl ? fl.span / 60 : null;
  const near = bl ? [bl.x - 1 / pxm(d) / 2, bl.y - 1 / pxm(d) / 2, bl.x + 1 / pxm(d) / 2, bl.y + 1 / pxm(d) / 2] : null;
  const e = bl ? m.ejecta(d, bl.tick, near) : { count: 0 };
  const rel = fm ? f.relief(fm, late[1]) : {};
  return {
    blast_tick: t,
    crater_area_m2: c.area_m2 ?? null, crater_width_m: c.bowl ? c.bowl.width_px * pxm(d) : null,
    depth_width: c.bowl?.depth_width ?? null, crater_pieces: c.pieces ?? null,
    hole_m: rel.hole_px === undefined ? null : rel.hole_px * pxm(d), heap_m: rel.heap_px === undefined ? null : rel.heap_px * pxm(d),
    throw_m: throwM, air_s: airS, aloft_peak_px: fl?.aloft_peak ?? null,
    // The time a throw to that height takes up and down, 2 sqrt(2h/g): debris that hangs, or drops, breaks it.
    air_ratio: throwM > 0 ? airS / (2 * Math.sqrt((2 * throwM) / G)) : null,
    debris: e.count, ejecta_p50: e.p50 ?? null,
    landed_1m: bl ? m.landedWithin(d, 'before', 'after', [bl.x, bl.y], 1 / pxm(d), bl.tick) : null,
    still_s: fm && t !== null ? f.stillAfter(fm, t) : null,
    late_px_s: fm ? f.changeRate(fm, late[0], late[1]) : null,
    settle_s: t === null ? null : m.settle(d, k, t, 0.05, 3),
    _crater: c.mask,
  };
}
const blastPlots = (d, k) => [m.filmPlot(d, k), m.regionPlot(d, k, 'vmax'), plot(d, 'particles', '', m.ch(d, 'particles')), plot(d, 'substeps', '', m.ch(d, 'substeps'))].filter(Boolean);

const blastWall = {
  about: 'the rifle 1.5 s at the bunker, then a grenade against its face: the chips, the bite, the rubble coming to rest',
  plan: [
    [0, 'gun', 'rifle'], [0, 'aim', 'bunker'], [0, 'region', 'wall', 'bunker', 40, true], [10, 'snap', 'before'],
    [20, 'fire', true], [110, 'fire', false], [130, 'mark', 'nade'], [130, 'nade', 'bunker', 3, 0.02],
    [134, 'shot', 'blast'], [160, 'shot', 'after'], [370, 'snap', 'after'], [372, 'shot', 'rest'], [375, 'end'],
  ],
  focus: ['bunker', 120, 70],
  seeds: [1, 2, 3],
  audit: [[131, 12, 'blast']],
  measure(d) {
    const [x, y] = [d.regions.wall.rect[0] + 40, d.regions.wall.rect[1] + 40];
    const rifle = d.events.impacts.filter((e) => e.tick - d.meta.from < 130), shots = d.events.shots.length;
    const b = blastMeasures(d, 'wall', [x - 45, y - 40, x + 10, y + 40], [310, 370]);
    return {
      rifle_cells_per_shot: shots ? rifle.reduce((s, e) => s + e.chips, 0) / shots : null,
      crater_area_m2: b.crater_area_m2, throw_m: b.throw_m, air_s: b.air_s, debris: b.debris,
      still_s: b.still_s, late_px_s: b.late_px_s, settle_s: b.settle_s, _crater: b._crater,
    };
  },
  plots: (d) => blastPlots(d, 'wall'),
};

// After the rest the figure walks in from 28 px left of the blast for 2.5 s, to 28 px right of it (short of the sand
// heap at 196): across the hole and the heap, or not.
const CROSS = 256;
const blastGround = {
  about: 'a grenade on the sod at x 150: the hole, the throw, where it lands, the rest, then the figure walks across',
  plan: [
    [0, 'place', 'groundAt', 20], [0, 'region', 'debris', ['groundAt', BLAST_X], 50, true], [5, 'snap', 'before'],
    [10, 'mark', 'nade'], [10, 'nade', 'groundAt', BLAST_X, 0.03], [14, 'shot', 'blast'], [24, 'shot', 'burst'],
    [60, 'shot', 'fly'], [250, 'snap', 'after'], [252, 'shot', 'rest'], [CROSS - 1, 'place', 'groundAt', BLAST_X - 28, 100],
    [CROSS, 'key', 'd', true], [CROSS + 150, 'key', 'd', false], [CROSS + 152, 'shot', 'crossed'], [CROSS + 155, 'end'],
  ],
  focus: [['groundAt', BLAST_X], 140, 70],
  seeds: [1, 2, 3],
  audit: [[11, 12, 'blast'], [40, 6, 'flight']],
  measure(d) {
    const [x0, y0, x1] = d.regions.debris.rect;
    const b = blastMeasures(d, 'debris', [x0, y0 + 10, x1, y0 + 70], [190, 250]);
    const x = m.ch(d, 'fig_x'), go = m.span(d, CROSS, CROSS + 151), goal = BLAST_X + 28;
    const over = go.find((i) => x[i] >= goal);
    const flat = (goal - x[go[0]]) / 110;
    const { settle_s, ...rest } = b;
    return {
      ...rest, crossed: over === undefined ? 0 : 1,
      cross_ratio: over === undefined ? null : m.sec(d, m.playTick(d, over) - CROSS) / flat, settle_s,
    };
  },
  plots: (d) => [...blastPlots(d, 'debris'), plot(d, 'fig x', 'px', m.ch(d, 'fig_x'))],
};

// Robin's report (#10): blasting a wall, the pixels stay active and jiggle. Two seconds of rifle and three grenades
// against the bunker, then 8 s; when the picture stops moving and how much still flickers at the end.
const settle = {
  about: 'the rifle 2 s and three grenades at the bunker, then 8 s: when the rubble stops moving on screen (pixel-game-4#10)',
  plan: [
    [0, 'gun', 'rifle'], [0, 'aim', 'bunker'], [0, 'region', 'wall', 'bunker', 60, true], [5, 'snap', 'before'], [10, 'fire', true],
    [130, 'fire', false], [130, 'nade', 'bunker', 3, 0.02], [150, 'nade', 'bunker', 3, 0.02], [170, 'nade', 'bunker', 3, 0.02],
    [174, 'shot', 'blast'], [410, 'shot', 'four'], [650, 'snap', 'after'], [652, 'shot', 'eight'], [655, 'end'],
  ],
  focus: ['bunker', 120, 70],
  seeds: [1, 2, 3],
  audit: [[400, 12, 'four']],
  measure(d) {
    const fm = f.film(d, 'wall'), last = d.events.blasts.at(-1), t = last ? last.tick - d.meta.from : null;
    const grains = m.parts(d, 'after').filter((p) => m.family(d, p[4]) === 'granular');
    return {
      still_s: t === null ? null : f.stillAfter(fm, t), late_px_s: f.changeRate(fm, 590, 650),
      settle_s: t === null ? null : m.settle(d, 'wall', t, 0.05, 3),
      grains_moving_end: grains.filter((p) => Math.hypot(p[2], p[3]) > 0.05).length, debris: d.events.chips.length,
    };
  },
  plots: (d) => blastPlots(d, 'wall'),
};

const pool = {
  about: 'the rifle 2.5 s into the pool from its bank: the splash, the water kept, a level and still surface after',
  plan: [
    [0, 'place', 'groundAt', 216, 120], [0, 'gun', 'rifle'], [0, 'aim', 'pool'], [0, 'region', 'pool', 'pool', 40, true], [5, 'snap', 'before'],
    [20, 'fire', true], [60, 'shot', 'splash'], [170, 'fire', false], [350, 'snap', 'after'], [352, 'shot', 'rest'], [355, 'end'],
  ],
  focus: ['pool', 120, 60],
  seeds: [1, 2, 3],
  audit: [[56, 8, 'splash']],
  measure(d) {
    const fm = f.film(d, 'pool'), w = m.matId(d, 'water');
    const water = (lab) => m.parts(d, lab).filter((p) => p[4] === w).length;
    return {
      splash_m: f.splash(fm, 20) * pxm(d),
      water_kept: water('after') / water('before'),
      surface_px: f.surfaceSpread(fm, fm.grid(350)),
      surface_start_px: f.surfaceSpread(fm, fm.first),
      still_s: f.stillAfter(fm, 170), late_px_s: f.changeRate(fm, 290, 350), calm_px_s: f.changeRate(fm, 6, 20),
      settle_s: m.settle(d, 'pool', 170, 0.05, 3),
    };
  },
  plots: (d) => [m.filmPlot(d, 'pool'), m.regionPlot(d, 'pool', 'ymax'), m.regionPlot(d, 'pool', 'vmax')].filter(Boolean),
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
  plots: (d) => [plot(d, 'particles', '', m.ch(d, 'particles')), m.regionPlot(d, 'all', 'moving'), plot(d, 'vmax', 'm/s', m.ch(d, 'vmax'))].filter(Boolean),
};

export const BLASTS = { 'blast-wall': blastWall, 'blast-ground': blastGround, settle, pool, mass };
