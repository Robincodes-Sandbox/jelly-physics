// The forest's fallen colour (#177). One pixel atlas is shared by both depths;
// the only frame work is wind, a lagged fall and drawing the already painted leaves.
// At a world scale (#235) the leaves keep their real size, about 7 cm, at their real place among the trees: they fall
// in the x1 wood's frame and are drawn where the scale's camera sees that spot, shrunk by q, the ratio of their
// distances, their fall and drift with them. Under 0.6 of x1's size a leaf is a speck or two of its colour, under a
// third of a pixel nothing (a layer of them not made at all); the scale's copies of the strip tile the wider view.
import { MARGIN, clamp, PAR, PAR_Z } from './kit.js';

// Atlas cells: eight turns, three face widths, six inks, two leaf sizes, in play pixels.
const CELL = 11, ANGLES = 8, FLIPS = [1, 0.6, 0.22], TAU = Math.PI * 2;
const SIZES = [[1.8, 0.9], [3, 1.35]];
const INKS = [[112, 94, 52], [111, 67, 45], [79, 65, 44], [84, 95, 63], [128, 109, 58], [100, 54, 49]];
// Fall, flutter, drag and settling choices, in play pixels and seconds.
const FALL = { base: 5, near: 12, variation: 0.35, swing: [2, 6], rate: [1.4, 3], lag: [0.4, 1.2], fadeIn: 1.2, rest: [2, 4] };
const DEPTH = { wind: [0.3, 0.85], floor: [0.65, 0.97], par: [1.5, 10], opacity: [0.48, 0.88], airOffset: 700 };
let atlas;

function sprites() {
  if (atlas) return atlas;
  atlas = document.createElement('canvas');
  atlas.width = CELL * ANGLES * FLIPS.length; atlas.height = CELL * INKS.length * SIZES.length;
  const g = atlas.getContext('2d'), img = g.createImageData(atlas.width, atlas.height), d = img.data;
  for (let size = 0; size < SIZES.length; size++) for (let ink = 0; ink < INKS.length; ink++) {
    for (let turn = 0; turn < ANGLES; turn++) for (let flip = 0; flip < FLIPS.length; flip++) {
      const a = turn * TAU / ANGLES, ca = Math.cos(a), sa = Math.sin(a), [rx, ry] = SIZES[size];
      const x0 = (turn * FLIPS.length + flip) * CELL, y0 = (size * INKS.length + ink) * CELL;
      for (let y = 0; y < CELL; y++) for (let x = 0; x < CELL; x++) {
        const dx = x + 0.5 - CELL / 2, dy = y + 0.5 - CELL / 2;
        const u = (dx * ca + dy * sa) / rx, v = (-dx * sa + dy * ca) / (ry * FLIPS[flip]);
        // A pointed blade and a short stalk; the narrowest atlas face is a pixel edge.
        const blade = Math.abs(u) <= 1 && Math.abs(v) <= Math.pow(1 - u * u, 0.7);
        const stalk = u > 0.8 && u < 1.35 && Math.abs(v) < 0.35;
        if (!blade && !stalk) continue;
        const vein = Math.abs(v) < 0.23 && Math.abs(u) < 0.85;
        const value = stalk ? 0.7 : vein ? 1.15 : 0.88 + 0.12 * (v < 0);
        const o = ((y0 + y) * atlas.width + x0 + x) * 4;
        for (let k = 0; k < 3; k++) d[o + k] = INKS[ink][k] * value;
        d[o + 3] = 255;
      }
    }
  }
  g.putImageData(img, 0, 0);
  return atlas;
}

export function leaves(W, H, rand, air, { n, z0, z1, size, cam, cam1 = cam }) {
  // Each depth's distance in the x1 wood (its parallax there is 15.2 D0 / Z), and at this scale.
  const deep = (z) => {
    const par1 = (DEPTH.par[0] + (DEPTH.par[1] - DEPTH.par[0]) * z), Z1 = (PAR * PAR_Z * cam1.D0) / par1, Zm = cam ? cam.D0 + Z1 - cam1.D0 : Z1, q = Z1 / Zm;
    return { q: Math.abs(q - 1) < 1e-9 ? 1 : q, par: cam ? Math.min(Math.max(par1, PAR), par1 * (cam.D0 / cam1.D0) * q) : par1, dy: cam ? cam.hor + (cam.f * (cam.h - cam1.h)) / Zm : 0 };
  };
  const len = 2 * SIZES[size][0];
  if (deep(z0).q * len < 0.35) return null;
  const c = document.createElement('canvas'); c.width = W + 2 * MARGIN; c.height = H + 2 * MARGIN;
  const g = c.getContext('2d'), source = sprites(), velocity = [0, 0];
  g.imageSmoothingEnabled = false;
  const span = W + 2 * MARGIN, mix = (a, b, k) => a + (b - a) * k;
  function spawn(leaf, initial = false) {
    const z = z0 + (z1 - z0) * rand();
    Object.assign(leaf, { z, x: rand() * span - MARGIN, y: H * (-0.08 + 0.29 * rand()), vx: 0, vy: 0,
      floor: H * mix(...DEPTH.floor, z) + (rand() - 0.5) * H * 0.035,
      fall: (FALL.base + FALL.near * z) * (1 - FALL.variation / 2 + FALL.variation * rand()),
      phase: rand() * TAU, rate: mix(...FALL.rate, rand()), swing: mix(...FALL.swing, z) * (0.7 + rand() * 0.6),
      lag: mix(...FALL.lag, rand()), tumble: rand() < 0.3, spin: rand() < 0.5 ? -1 : 1,
      ink: Math.floor(rand() * INKS.length), age: 0, rest: 0, restFor: mix(...FALL.rest, rand()) });
    if (initial) { leaf.y += rand() * (leaf.floor - leaf.y); leaf.age = FALL.fadeIn; }
    Object.assign(leaf, deep(z));
    return leaf;
  }
  const inks = INKS.map(([r, gg, b]) => `rgb(${r},${gg},${b})`), cx = W / 2, hor1 = cam1 ? cam1.hor : H / 2;
  const falling = Array.from({ length: n }, () => spawn({}, true));
  return { c, par: 0, anim(t, dt, pos = { x: 0, y: 0 }) {
    g.clearRect(0, 0, c.width, c.height);
    for (const leaf of falling) {
      if (dt > 0) {
        leaf.age += dt;
        if (leaf.rest > 0) {
          leaf.rest += dt;
          if (leaf.rest >= leaf.restFor) spawn(leaf);
        } else {
          air.at(leaf.x, leaf.y + DEPTH.airOffset * leaf.z, t, velocity);
          const lag = 1 - Math.exp(-dt / leaf.lag), windScale = mix(...DEPTH.wind, leaf.z);
          leaf.vx += (velocity[0] * windScale - leaf.vx) * lag;
          leaf.vy += (velocity[1] * windScale * 0.22 - leaf.vy) * lag;
          leaf.phase += leaf.rate * dt;
          const fall = leaf.tumble ? 0.85 : 0.42 + 0.58 * Math.abs(Math.cos(leaf.phase));
          leaf.x = ((leaf.x + leaf.vx * dt + MARGIN + span) % span) - MARGIN;
          leaf.y += Math.max(1, leaf.fall * fall + leaf.vy) * dt;
          if (leaf.y >= leaf.floor) { leaf.y = leaf.floor; leaf.rest = Number.EPSILON; }
        }
      }
      const swing = leaf.rest ? 0 : leaf.swing * Math.sin(leaf.phase);
      const angle = leaf.tumble ? leaf.phase * leaf.spin : 0.65 * Math.sin(leaf.phase) + 0.3 * leaf.spin;
      const turn = ((Math.round(angle * ANGLES / TAU) % ANGLES) + ANGLES) % ANGLES;
      const face = Math.abs(Math.cos(leaf.phase * (leaf.tumble ? 1.7 : 0.7)));
      const flip = face > 0.7 ? 0 : face > 0.3 ? 1 : 2;
      const { q, par } = leaf, fade = leaf.rest ? 1 - leaf.rest / leaf.restFor : clamp(leaf.age / FALL.fadeIn, 0, 1);
      g.globalAlpha = fade * mix(...DEPTH.opacity, leaf.z);
      if (q === 1) {
        const x = Math.round(leaf.x + swing - pos.x * par + MARGIN - CELL / 2);
        const y = Math.round(leaf.y - pos.y * par * 0.6 + MARGIN - CELL / 2);
        g.drawImage(source, (turn * FLIPS.length + flip) * CELL, (size * INKS.length + leaf.ink) * CELL, CELL, CELL, x, y, CELL, CELL);
        continue;
      }
      // Seen from farther: where the camera sees this spot, the strip repeated across the wider view.
      const L = q * len * (0.4 + 0.6 * face), y = Math.round(leaf.dy + q * (leaf.y - hor1) - pos.y * par * 0.6 + MARGIN);
      if (q < 0.6) { g.globalAlpha *= Math.min(1, 0.5 * L * L); if (g.globalAlpha < 0.06) continue; }
      g.fillStyle = inks[leaf.ink];
      const lo = Math.floor((cx - (cx + MARGIN) / q + MARGIN) / span) - 1, hi = Math.ceil((cx + (cx + MARGIN) / q + MARGIN) / span);
      for (let k = lo; k <= hi; k++) {
        const x = Math.round(cx + q * (leaf.x + swing + k * span - cx) - pos.x * par + MARGIN);
        if (x < 0 || x >= c.width) continue;
        if (q >= 0.6) g.drawImage(source, (turn * FLIPS.length + flip) * CELL, leaf.ink * CELL, CELL, CELL, x - CELL / 2, y - CELL / 2, CELL, CELL);
        else g.fillRect(x, y, L >= 1.5 ? 2 : 1, 1);
      }
    }
    g.globalAlpha = 1;
  } };
}
