// The laser cannon (pixel-game-4#111, docs/plans/weapons.md "Round five"): held, the beam is on every engine tick. The
// rays, the melting and the heat are the engine's (`GpuView::beam`, crates/webgpu/src/laser.rs, jp-play's laser.rs);
// this file asks for a tick of it at the power and diameter the sliders set, and draws what came back: a white core
// along each ray, a wide additive glow round it, a bloom at the stop, and the struck cells' glow as they heat and cool.

// The sliders' steps: power from the row's least to its most, three a decade; the diameter's in mm.
const POWER_PER_DECADE = 3;
const DIAMETERS_MM = [5, 10, 15, 25, 40, 60, 100, 150];
// The glow of a struck cell fades over this much real time once the beam leaves it (drawing only; the engine's cell
// keeps its heat on its own time constant).
const GLOW_S = 1.2;
// Ledger names, in GpuView::beam's order.
const LEDGER = ['emitted', 'slab', 'reflected', 'ground', 'spent', 'conducted', 'loose', 'out', 'melted_kg', 'charred_kg', 'body'];

export class Laser {
  constructor(view) {
    this.view = view;
    this.row = JSON.parse(view.laser_row());
    const d = Math.log10(this.row.power_max / this.row.power_min);
    this.powers = Array.from({ length: Math.round(d * POWER_PER_DECADE) + 1 }, (_, i) => this.row.power_min * 10 ** (i / POWER_PER_DECADE));
    this.diameters = DIAMETERS_MM.filter((m) => m >= this.row.diameter_min && m <= this.row.diameter_max);
    this.power = this.nearest(this.powers, this.row.power);
    this.diameter = this.nearest(this.diameters, this.row.diameter);
    this.rays = [];
    this.glow = new Map();
    this.on = false;
    // For the checks: ticks fired, the last sweep and energy a square metre, and the ledger since the start.
    this.stats = { ticks: 0, sweep: 0, e_area: 0, spots: 0, ledger: {} };
  }

  nearest(list, v) { return list.reduce((a, b) => (Math.abs(Math.log(b / v)) < Math.abs(Math.log(a / v)) ? b : a)); }

  // One engine tick of the beam from (x, y) world pixels at `aim` rad.
  tick(x, y, aim) {
    const o = this.view.beam(x, y, aim, this.power, this.diameter);
    this.on = true;
    let i = 0;
    const nr = o[i++];
    this.rays = [];
    for (let k = 0; k < nr; k++, i += 4) this.rays.push(Array.from(o.subarray(i, i + 4)));
    const ng = o[i++];
    const now = performance.now();
    for (let k = 0; k < ng; k++, i += 3) this.glow.set(`${o[i]},${o[i + 1]}`, { x: o[i], y: o[i + 1], f: o[i + 2], at: now });
    const s = this.stats;
    s.ticks++;
    [s.sweep, s.e_area, s.spots] = [o[i], o[i + 1], o[i + 2]];
    i += 3;
    LEDGER.forEach((n, k) => { s.ledger[n] = o[i + k]; });
    s.blown = (s.blown ?? 0) + o[i + LEDGER.length];
  }

  off() {
    if (this.on) this.view.beam_off();
    this.on = false;
    this.rays = [];
  }

  busy() { return this.on || this.glow.size > 0; }

  // Into `g`, already in world pixels y up with 'lighter' compositing.
  draw(g) {
    const now = performance.now();
    for (const [k, c] of this.glow) {
      const a = c.f * Math.max(0, 1 - (now - c.at) / 1000 / GLOW_S);
      if (a <= 0.01) { this.glow.delete(k); continue; }
      g.fillStyle = `rgba(255,${Math.round(90 + 120 * a)},${Math.round(30 * a)},${0.85 * a})`;
      g.fillRect(c.x, c.y, 2, 2);
    }
    if (!this.on || !this.rays.length) return;
    const w = Math.max(1, this.diameter / 15);
    const [a0, b0] = [this.rays[0], this.rays[this.rays.length - 1]];
    const [x0, y0] = [(a0[0] + b0[0]) / 2, (a0[1] + b0[1]) / 2];
    const mid = this.rays[this.rays.length >> 1];
    const [x1, y1] = [mid[2], mid[3]];
    const flick = 0.85 + 0.15 * Math.sin(now / 23);
    g.lineCap = 'round';
    // The glow: wide and faint, then narrower and brighter, then the white core along each ray.
    for (const [lw, a, c] of [[w * 9, 0.07, '255,60,40'], [w * 4, 0.16, '255,90,70'], [w * 1.8, 0.4, '255,170,150']]) {
      g.strokeStyle = `rgba(${c},${a * flick})`; g.lineWidth = lw;
      g.beginPath(); g.moveTo(x0, y0); g.lineTo(x1, y1); g.stroke();
    }
    g.strokeStyle = `rgba(255,250,245,${0.95 * flick})`; g.lineWidth = 0.9;
    for (const r of this.rays) { g.beginPath(); g.moveTo(r[0], r[1]); g.lineTo(r[2], r[3]); g.stroke(); }
    // The bloom at the stop and a smaller one at the aperture.
    for (const [x, y, rr, a] of [[x1, y1, 7 * w, 0.75], [x0, y0, 3 * w, 0.5]]) {
      const b = g.createRadialGradient(x, y, 0, x, y, rr);
      b.addColorStop(0, `rgba(255,255,240,${a * flick})`); b.addColorStop(0.35, `rgba(255,160,90,${0.5 * a * flick})`); b.addColorStop(1, 'rgba(255,60,30,0)');
      g.fillStyle = b; g.fillRect(x - rr, y - rr, 2 * rr, 2 * rr);
    }
  }
}

// Watts and millimetres as the panel shows them.
export const watts = (p) => (p >= 1e6 ? `${+(p / 1e6).toPrecision(2)} MW` : `${+(p / 1e3).toPrecision(2)} kW`);
