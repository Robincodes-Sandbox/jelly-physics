// The hose (pixel-game-4#513): one nozzle that stays where it is put and sprays by itself. A press sets it down, the
// drag from there is its aim, and the length of the drag is its pressure. It is drawn over the toy whatever tool is
// in hand; with the hose in hand it also shows its strength and where the jet would land in open air.

// The slowest and fastest jet of water, m/s: a trickle at the foot of the nozzle, and one that crosses the box.
const SLOW = 1.6, FAST = 13;
// The drag before it sets anything, and at full pressure: css px, or on a small screen that share of its short side.
const DEAD = 14, FULL = 170, SHARE = 0.4;
// A press this near the hose takes hold of it, css px.
const GRAB = 30;
// Too thick to be pushed along by what follows.
const THICK = new Set(['lava', 'honey', 'tar', 'crude', 'molten glass', 'baked beans', 'creamed corn']);
// Gravity, and the engine's own slowest jet, which its pressure range starts at (crates/gpu live/pour.rs).
const G = 9.81, LEAST_M_S = 0.3;
export const BARS = 5;

const turned = (s) => [Math.sin(s.aim), Math.cos(s.aim)];

// view() the running engine or null, metre() a world pixel's metres, fine() the canvas's pixels to one of the world's.
export function hose(host, view, metre, fine) {
  const c = document.createElement('canvas');
  c.id = 'hose-mark';
  c.setAttribute('aria-hidden', 'true');
  host.append(c);
  const g = c.getContext('2d');
  // { x, y in world px from the top left, aim from straight down, positive to the right, level 0 to 1, px wide, material, on }
  let it = null, was = '';
  const pressure = (s) => {
    const [lo] = view().hose_range(s.px);
    return lo * (SLOW * (FAST / SLOW) ** s.level / LEAST_M_S) ** 2;
  };
  const send = () => {
    const v = view();
    if (!v) return;
    if (it?.on) v.set_hose(it.x * fine(), it.y * fine(), it.px, it.material.id, it.aim, pressure(it)); else v.stop_hose();
  };
  const bars = (level) => 1 + Math.min(BARS - 1, Math.floor(level * BARS));

  const pipe = (s, z, live) => {
    const w = Math.max(9, s.px * z), long = 26;
    g.save();
    g.rotate(-s.aim);
    // Down the page is along the aim: the collar behind, the mouth at the hose's own point.
    for (const [grow, col] of [[3, '#000'], [1.5, '#fff']]) {
      g.fillStyle = col;
      g.fillRect(-w / 2 - 2 - grow, -long - grow, w + 4 + 2 * grow, 9 + 2 * grow);
      g.fillRect(-w / 2 - grow, -long - grow, w + 2 * grow, long + 2 * grow);
    }
    g.fillStyle = live ? '#2f6fd0' : '#6a7180';
    g.fillRect(-w / 2, -long, w, long);
    g.fillStyle = live ? '#ffd23f' : '#aab1bf';
    g.fillRect(-w / 2 - 2, -long, w + 4, 9);
    g.restore();
  };
  // The strength: five steps along the aim, filled up to the pressure.
  const strength = (s) => {
    const n = bars(s.level);
    g.save();
    g.rotate(-s.aim);
    for (let i = 0; i < BARS; i++) {
      const y = 12 + i * 15, w = 9 + i * 3.5;
      for (const [grow, col] of [[2.5, '#000'], [0, i < n ? '#ffd23f' : '#4a5162']]) {
        g.beginPath();
        g.moveTo(-w, y); g.lineTo(0, y + 9); g.lineTo(w, y);
        g.lineWidth = 5 + 2 * grow; g.strokeStyle = col; g.lineJoin = 'miter'; g.stroke();
      }
    }
    g.restore();
  };
  // Where the jet goes with nothing in its way: world px from the hose, y down, a point every 35 ms. A stream aimed
  // upward is carried higher than a thrown stone would be: what follows pushes what is ahead, and it widens as it
  // slows. `lift` is that extra height in nozzle widths, fitted to 32 recorded jets of water, oil, sand, lava and honey.
  // More for grains, none for what is too thick to be pushed along.
  const flight = (s) => {
    const m = metre(), v0 = view().hose_speed(pressure(s), s.material.id, s.px) / m, fall = G / m, [ax, ay] = turned(s);
    const up = Math.max(0, -ay), lift = (THICK.has(s.material.name) ? 0 : s.material.grain ? 1.5 : 1) * (0.16 + 0.3 * up + up ** 8);
    const v = Math.sqrt(v0 * v0 + fall * s.px * lift) * (1 - 0.02 * Math.min(1, (v0 * m) / FAST));
    // Slow and steep, it piles up at the top and is shouldered aside by what follows; a fast one is not.
    const slow = Math.min(1, Math.max(0, (32 - (v0 * v0) / (fall * s.px)) / 26));
    const side = lift ? Math.sign(ax) * 0.5 * up ** 8 * slow * Math.sqrt(fall * s.px) : 0;
    const path = Array.from({ length: 60 }, (_, n) => { const t = 0.02 + n * 0.035; return [(ax * v + side) * t, ay * v * t + 0.5 * fall * t * t]; });
    // Honey and lava sag and stretch once they fall, by more the slower they leave: their dots stop there.
    return THICK.has(s.material.name) ? path.filter(([, y]) => y < 2 * s.px) : path;
  };
  const arc = (s, z, box) => {
    for (const [px, py] of flight(s)) {
      const x = px * z, y = py * z;
      if (Math.hypot(x, y) < 92) continue;
      if (s.x * z + x < 0 || s.x * z + x > box.w || s.y * z + y > box.h) break;
      g.fillStyle = '#000'; g.fillRect(x - 3, y - 3, 6, 6);
      g.fillStyle = '#fff'; g.fillRect(x - 1.5, y - 1.5, 3, 3);
    }
  };

  return {
    get: () => it,
    bars: () => (it ? bars(it.level) : 0),
    path: () => (it ? flight(it) : []),
    near: (x, y, z) => !!it && Math.hypot(x - it.x, y - it.y) * z < GRAB,
    // A new spot keeps the last aim and strength; the first one of all points into the box.
    put(x, y, s) { it = { aim: s.aim, level: 0.5, ...it, x, y, px: s.px, material: s.material, on: true }; send(); },
    // The drag from the hose, css px.
    drag(dx, dy) {
      const d = Math.hypot(dx, dy);
      if (!it || d < DEAD) return;
      it.aim = Math.atan2(dx, dy);
      it.level = Math.min(1, (d - DEAD) / (Math.min(FULL, SHARE * Math.min(host.clientWidth, host.clientHeight)) - DEAD));
      it.on = true;
      send();
    },
    fill(material) { if (it) { it.material = material; send(); } },
    width(px) { if (it && it.px !== px) { it.px = px; send(); } },
    run(on) { if (it) { it.on = on; send(); } },
    remove() { it = null; send(); },
    // For Undo: the hose as it was, put back as it was.
    keep: () => (it ? { ...it } : null),
    back(s) { it = s ? { ...s } : null; send(); },
    // at: the canvas's place in the host and its scale; hand: the hose is the tool; ghost: where a press would put it.
    show(at, hand, ghost) {
      const s = ghost ?? it;
      if (!s || !at) { if (was) { was = ''; c.style.display = 'none'; } return; }
      const w = host.clientWidth, h = host.clientHeight, k = Math.min(2, devicePixelRatio || 1);
      const key = JSON.stringify([at, hand, ghost, it && { ...it, material: it.material.name }, w, h, k]);
      if (key === was) return;
      if (!was) c.style.display = 'block';
      was = key;
      if (c.width !== Math.round(w * k) || c.height !== Math.round(h * k)) { c.width = Math.round(w * k); c.height = Math.round(h * k); }
      g.setTransform(k, 0, 0, k, 0, 0);
      g.clearRect(0, 0, w, h);
      for (const [n, faint] of [[it, false], [ghost, true]]) {
        if (!n) continue;
        g.save();
        g.translate(at.x + n.x * at.z, at.y + n.y * at.z);
        g.globalAlpha = faint ? 0.6 : 1;
        if (hand && !faint) { arc(n, at.z, at); strength(n); }
        pipe(n, at.z, n.on);
        g.restore();
      }
    },
  };
}
