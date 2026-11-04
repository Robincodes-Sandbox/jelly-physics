// The game harness's scenarios (pixel-game-4#9): small situations a player knows, each an input plan for
// public/demo/drive.js, the regions the recorder watches (with a film where what matters is what visibly moves), where
// the filmstrip and the audit look, and the measures taken from the dump. Bands live in data/game-bands.toml.
// The world (408 by 224 px at 1.5 cm): spawn x 122 on sod, the bunker x 57 to 115, a loose sand heap at x 196, the
// pool x 228 to 294, a timber post at 327, a brick wall at 351. The figure here, the blasts in blasts.mjs.
// `seeds` runs a scenario over several seeds (rounds' spread, fragments) and judges the median; `audit` names the
// windows `--audit` photographs, [play tick, frames, label], beyond the default still window at the end.
import * as m from './measure.mjs';
import { BLASTS } from './blasts.mjs';

const G = 9.81;
const pxm = (d) => d.meta.pixel_m;
const { sec, plot } = m;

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
  about: 'stand 0.5 s, walk right 0.6 s, let go: the run-up, the speed, the stop',
  plan: [[0, 'aim', 'ground', 60], [30, 'shot', 'start'], [30, 'key', 'd', true], [50, 'shot', 'walking'], [66, 'key', 'd', false], [130, 'shot', 'stopped'], [131, 'end']],
  focus: [['ground', 30], 160, 60],
  audit: [[28, 12, 'start'], [62, 12, 'letgo']],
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
      ...characterMeasures(d),
    };
  },
  plots: (d) => [plot(d, 'x', 'px', m.ch(d, 'fig_x')), plot(d, 'speed', 'px/s', m.speedX(d)), plot(d, 'y', 'px', m.ch(d, 'fig_y'))],
};

const jump = {
  about: 'stand, Space for two ticks: how high, against v^2/2g, and the landing',
  plan: [[0, 'aim', 'ground', 60], [30, 'key', ' ', true], [32, 'key', ' ', false], [52, 'shot', 'apex'], [130, 'end']],
  focus: [['ground', 0], 80, 80],
  audit: [[30, 12, 'takeoff']],
  measure(d) {
    const y = m.ch(d, 'fig_y'), g = m.ch(d, 'ground'), air = m.span(d, 30, 130);
    const y0 = y[m.span(d, 25, 30).at(-1)];
    const off = air.find((i) => !g[i]), on = off === undefined ? undefined : air.find((i) => i > off && g[i]);
    // The take-off speed of the parabola through the samples: the first tick's rise over dt, plus the g dt / 2 that
    // tick's gravity took from it. The integrator's own lag is then in the speed, and the law is the trajectory's.
    const dt = d.meta.tick_s, v0 = off === undefined ? 0 : ((y[off] - y0) / dt) * pxm(d) + (G * dt) / 2;
    const apex = (m.max(air.map((i) => y[i])) - y0) * pxm(d);
    return {
      takeoff_m_s: v0, apex_m: apex, apex_ratio: apex / ((v0 * v0) / (2 * G)),
      airtime_s: on === undefined ? null : sec(d, m.playTick(d, on) - m.playTick(d, off) + 1),
      land_error_px: on === undefined ? null : Math.abs(y[air.at(-1)] - y0),
    };
  },
  plots: (d) => [plot(d, 'y', 'px', m.ch(d, 'fig_y')), plot(d, 'vy', 'px/s', m.ch(d, 'fig_vy'))],
};

// A ramp of 1 px every 2 px (27 degrees) from 12 px ahead, a plateau, a 3 px step, then a 4 px one.
const RAMP = [12, 32], STEP3 = 42, STEP4 = 52;
const slopeStep = {
  about: 'a 27 degree ramp, a 3 px kerb that should be walked up, a 4 px step that should need a jump',
  plan: [
    [0, 'aim', 'ground', 80],
    ...Array.from({ length: 10 }, (_, k) => [1, 'block', 'rock', RAMP[0] + 2 * k, RAMP[0] + 2 * k + 2, k + 1]),
    [1, 'block', 'rock', RAMP[1], STEP3, 10], [1, 'block', 'rock', STEP3, STEP4, 13], [1, 'block', 'rock', STEP4, STEP4 + 12, 17],
    [20, 'shot', 'built'], [20, 'key', 'd', true], [140, 'key', 'd', false], [150, 'shot', 'end'], [151, 'end'],
  ],
  focus: [['ground', 35], 120, 50],
  measure(d) {
    const x = m.ch(d, 'fig_x'), y = m.ch(d, 'fig_y'), g = m.ch(d, 'ground'), x0 = x[0];
    const where = (a, b) => x.map((_, i) => i).filter((i) => x[i] >= x0 + a && x[i] < x0 + b && m.playTick(d, i) > 20);
    const ramp = where(RAMP[0], RAMP[1]), plateau = where(STEP3 - 8, STEP3 - 2), top = where(STEP3 + 2, STEP4 - 1);
    const med = (idx) => m.quantile(idx.map((i) => y[i]), 0.5);
    return {
      ramp_ground_share: ramp.length ? m.mean(ramp.map((i) => g[i])) : null,
      step3_climbed_px: plateau.length && top.length ? med(top) - med(plateau) : null,
      step4_blocked: x.at(-1) < x0 + STEP4 ? 1 : 0,
    };
  },
  plots: (d) => [plot(d, 'x', 'px', m.ch(d, 'fig_x')), plot(d, 'y', 'px', m.ch(d, 'fig_y'))],
};

// Runs of consecutive frames in which a channel is non-zero.
const runs = (a) => { const out = []; let n = 0; for (const v of a) { if (v) n++; else if (n) { out.push(n); n = 0; } } if (n) out.push(n); return out; };

const fireRecoil = {
  about: 'the rifle held 2 s at the ground ahead: rate, the kick, standing ground, the flash, every round seen to land',
  plan: [[0, 'gun', 'rifle'], [0, 'aim', 'ground', 40], [30, 'fire', true], [42, 'shot', 'firing'], [150, 'fire', false], [210, 'end']],
  focus: [['ground', 20], 100, 60],
  seeds: [1, 2, 3],
  audit: [[30, 12, 'burst']],
  measure(d) {
    const s = d.events.shots, x = m.ch(d, 'fig_x'), burst = m.span(d, 30, 150);
    const after = (t, k) => x[m.at(d, t + k)] ?? x.at(-1);
    // A round is seen to land when it breaks something or throws a spark within 3 ticks of leaving the muzzle (at
    // 40 px, 900 m/s, it arrives in the tick it leaves).
    const seen = s.filter((e) => d.events.impacts.some((h) => h.tick >= e.tick && h.tick <= e.tick + 3 && h.chips + h.sparks > 0));
    const fl = runs(m.ch(d, 'flashes').slice(burst[0], burst.at(-1) + 1));
    return {
      shots: s.length,
      rate_hz: s.length > 1 ? (s.length - 1) / sec(d, s.at(-1).tick - s[0].tick) : null,
      impulse_Ns: m.mean(s.map((e) => e.impulse)),
      recoil_cm: s.length ? m.mean(s.map((e) => Math.abs(after(e.tick, 3) - after(e.tick, 0)))) * pxm(d) * 100 : null,
      drift_m: Math.abs(x[burst.at(-1)] - x[burst[0]]) * pxm(d),
      flash_latency_ticks: d.events.flashes.length ? m.max(d.events.flashes.map((f) => f.drawn - f.born)) : null,
      flash_frames: fl.length ? m.quantile(fl, 0.5) : null,
      shake_px: m.max(burst.map((i) => m.ch(d, 'shake')[i])),
      seen_share: s.length ? seen.length / s.length : null,
    };
  },
  plots: (d) => [plot(d, 'x', 'px', m.ch(d, 'fig_x')), plot(d, 'flashes', '', m.ch(d, 'flashes')), plot(d, 'shots', '', m.ch(d, 'shots'))],
};

// Cover: a packed sand bank 30 px (45 cm) thick and 30 px high 30 px ahead, rifle rounds into it at chest height.
const COVER = [30, 60];
const cover = {
  about: 'ten rifle rounds into a 45 cm packed sand bank at chest height: how deep they go, whether any come through',
  plan: [
    [0, 'gun', 'rifle'], [1, 'block', 'packed sand', COVER[0], COVER[1], 30], [2, 'aim', 'fig', 80, 14],
    [2, 'region', 'bank', 'fig', 64, true], [20, 'shot', 'built'], [20, 'fire', true], [80, 'fire', false], [82, 'shot', 'hit'],
    [200, 'shot', 'rest'], [201, 'end'],
  ],
  focus: [['fig', 45, 14], 100, 50],
  seeds: [1, 2, 3],
  audit: [[20, 8, 'first']],
  measure(d) {
    const x0 = d.channels.fig_x[0], face = Math.round(x0 + COVER[0]), back = Math.round(x0 + COVER[1]);
    const rifle = d.events.ends.filter((e) => e.round >= 0);
    const inside = rifle.filter((e) => e.x >= face - 1 && e.x < back && e.v < 30);
    const through = rifle.filter((e) => e.x >= back);
    const depths = inside.map((e) => Math.max(0, e.x - face) * pxm(d));
    return {
      rounds: rifle.length, depth_m: m.quantile(depths, 0.5), depth_max_m: depths.length ? m.max(depths) : null,
      through: through.length, stopped_share: rifle.length ? inside.length / rifle.length : null,
    };
  },
  plots: (d) => [m.filmPlot(d, 'bank')].filter(Boolean),
};

// The pistol (pixel-game-4#110) held 2 s at the ground ahead, the same plan as the rifle's: its rate, its kick, every round seen to land.
const firePistol = {
  ...fireRecoil,
  about: 'the pistol held 2 s at the ground ahead: rate, the kick, standing ground, every round seen to land',
  plan: [[0, 'gun', 'pistol'], [0, 'aim', 'ground', 40], [30, 'fire', true], [42, 'shot', 'firing'], [150, 'fire', false], [210, 'end']],
  audit: [[30, 12, 'burst']],
};

export const SCENARIOS = { walk, jump, 'slope-step': slopeStep, 'fire-recoil': fireRecoil, 'fire-pistol': firePistol, cover, ...BLASTS };
