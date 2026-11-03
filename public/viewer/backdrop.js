// The sandbox's backdrop (pixel-game-4#50): a deep underground hall behind the engine's canvas, which draws its air
// clear (`view.clear_air`, as the demo's #13 backdrop). Far off, colossal pillars and a dam wall with one lit door at
// its foot; nearer, stepped terraces, a viaduct on arches and a stair that stops in the air; nearest, the ceiling's
// beams and a pillar at the edge. A pale haze far off with the structures dark against it, darkest at the floor
// where matter piles (ADR 0083).
// Every layer is built once from a fixed seed, a pixel a play pixel, value-dithered on a 4x4 Bayer grid, and is its
// own canvas the compositor moves: the pointer over the page slides each layer a few play pixels by its depth, eased,
// and the haze drifts. Nothing is drawn per frame; a frame only sets a transform when a layer's offset has moved a
// device pixel. Off on the CPU path, in the hinterland (?flats), under ?backdrop=0, and still under
// prefers-reduced-motion or a coarse pointer.
// POTENTIAL: a seed per start, so each sandbox opens on a different hall; a slow swing of the far door's light.

const SEED = 50;
// Play pixels of layer beyond the view on every side: room for the largest shift.
const MARGIN = 12;
// The eased offset's time constant, seconds; the haze's drift, play px a second.
const EASE_S = 0.45, DRIFT = 0.9;
// The air the engine drew before (look.background): the stepper's kept frames and the stills are filled with it.
export const AIR = '#141518';
const SERIES = 1800;
// The light: a value's colour in shadow and in the light, the haze's peak, the door's glow, and the roof's shaft
// (its x at the top and its lean, as shares of the width, then its value). Chosen over a teal cistern and a warm
// dust (#50): cool slate sets off sand and lava and stays under water's blue.
// Robin, 2026-11-03 (#84): "light in the distance, but you can see the darkness of the structures": the void is a pale
// haze far off (`base`, `haze`), the structures dark against it, nearer ones darker (ADR 0083).
const LOOK = { cold: [0.84, 0.95, 1.13], warm: [1.45, 1.08, 0.62], base: 0.11, haze: 0.36, door: 0.05, shaft: [0.4, 0.12, 0.06] };

const q = new URLSearchParams(location.search);
const WANTED = q.get('backdrop') !== '0' && (Number(q.get('flats')) || 1) <= 1;
const motion = () => !matchMedia('(prefers-reduced-motion: reduce)').matches && !matchMedia('(pointer: coarse)').matches;

function mulberry(a) {
  return () => { a = (a + 0x6d2b79f5) >>> 0; let t = a; t = Math.imul(t ^ (t >>> 15), t | 1); t ^= t + Math.imul(t ^ (t >>> 7), t | 61); return ((t ^ (t >>> 14)) >>> 0) / 4294967296; };
}
const clamp = (v, a, b) => Math.max(a, Math.min(b, v));
const smooth = (a, b, v) => { const t = clamp((v - a) / (b - a), 0, 1); return t * t * (3 - 2 * t); };
const BAYER = [0, 8, 2, 10, 12, 4, 14, 6, 3, 11, 1, 9, 15, 7, 13, 5].map((b) => (b + 0.5) / 16 - 0.5);
const bayer = (x, y) => BAYER[(y & 3) * 4 + (x & 3)];
// A periodic 1D value noise of `n` knots over [0, n).
function noise1(rand, n) {
  const k = Array.from({ length: n }, rand);
  return (u) => { const x = ((u % n) + n) % n, i = Math.floor(x), f = x - i, s = f * f * (3 - 2 * f); return k[i] * (1 - s) + k[(i + 1) % n] * s; };
}

// The hall for a view of W x H play pixels: the layers, back to front, each a canvas (W + 2 MARGIN) wide (twice that
// for a drifting one) with its parallax in play px at the pointer's full travel.
function build(W, H) {
  const rand = mulberry(SEED);
  const LW = W + 2 * MARGIN, LH = H + 2 * MARGIN;
  // Rows from the top: the haze's brightest band, the far door, the abyss's fog line.
  const HZ = 0.47 * H, door = [Math.round(0.635 * W), Math.round(0.455 * H)];
  // The void's value at (x, y): dark overhead, a band of haze at mid height, a glow about the far door, a shaft of
  // light from the roof, and falling to near black toward the floor. `warm` 0..1 tints toward the light's colour.
  // The farthest rank of pillars is in it, a shade under the haze.
  const ghosts = Array.from({ length: 11 }, (_, i) => [((i + 0.3 + 0.4 * rand()) / 11) * W, 3 + 3 * rand()]);
  const void_ = (x, y) => {
    const yn = y / H, xn = x / W;
    const band = Math.exp(-(((y - HZ) / (0.22 * H)) ** 2));
    const g = Math.exp(-(((x - door[0]) / (0.15 * W)) ** 2) - (((y - door[1]) / (0.1 * H)) ** 2));
    const sx = (LOOK.shaft[0] + LOOK.shaft[1] * yn) * W, shaft = LOOK.shaft[2] * Math.exp(-(((x - sx) / (0.035 * W)) ** 2)) * (1 - smooth(0.15, 0.7, yn));
    const floor = 1 - 0.78 * smooth(0.5, 0.97, yn), roof = 0.45 + 0.55 * smooth(0.02, 0.32, yn);
    const edge = 1 - 0.4 * Math.abs(xn - 0.55) ** 2;
    let v = (LOOK.base + LOOK.haze * band + LOOK.door * g + shaft) * floor * roof * edge;
    if (ghosts.some(([gx, gw]) => Math.abs(x - gx) < gw / 2)) v *= 0.8 + 0.2 * smooth(0.3, 0.75, yn);
    return [v, 0.85 * g];
  };
  const colour = (v, w) => LOOK.cold.map((c, i) => v * (c + (LOOK.warm[i] - c) * w));

  // A layer from paint(x, y) -> [value, alpha, warm] or null, in play px with y down from the view's top; `wide`
  // repeats it twice across for drift, `period` x the noise's wrap.
  function layer(paint, { wide = false, step = 2.2 } = {}) {
    const cw = wide ? 2 * LW : LW;
    const c = document.createElement('canvas');
    c.width = cw; c.height = LH;
    const g = c.getContext('2d'), img = g.createImageData(cw, LH), d = img.data;
    for (let r = 0; r < LH; r++) {
      for (let k = 0; k < cw; k++) {
        const p = paint((k % LW) - MARGIN, r - MARGIN);
        if (!p) continue;
        const [v, a, w = 0] = p;
        // Dithered to `step` levels of 255 in value, so the gradients read as pixel art, not banding.
        const qv = Math.max(0, Math.round((v * 255) / step + bayer(k, r)) * step) / 255;
        const [cr, cg, cb] = colour(qv, w);
        const o = (r * cw + k) * 4;
        d[o] = clamp(cr * 255, 0, 255); d[o + 1] = clamp(cg * 255, 0, 255); d[o + 2] = clamp(cb * 255, 0, 255);
        d[o + 3] = clamp(Math.round(a * 8 + bayer(r, k)) / 8, 0, 1) * 255;
      }
    }
    g.putImageData(img, 0, 0);
    return c;
  }

  // Far: pillars from beyond the ceiling down into the abyss's fog, and between two of them a battered dam wall
  // in courses, slots in rows, a lit door at its foot. Values a shade under the haze, sinking into it lower down.
  const pillars = [[0.035, 13], [0.205, 15], [0.37, 11], [0.505, 9], [0.87, 16], [0.985, 12]].map(([u, w]) => [u * W, w * (W / 400)]);
  const dam = { x0: 0.53 * W, x1: 0.77 * W, top: 0.235 * H };
  // Slots in the dam's face: one pixel at the middle of a 5 x 6 cell, a third of the cells.
  const slot = (x, y) => x % 5 === 2 && y % 6 === 3 && mulberry(Math.floor(x / 5) * 977 + Math.floor(y / 6) * 31 + SEED)() < 0.34;
  const far = layer((x, y) => {
    const [hv, hw] = void_(x, y), yn = y / H;
    const sink = smooth(0.42, 0.72, yn);
    let v = null;
    for (const [px, pw] of pillars) {
      const dx = x - px;
      if (Math.abs(dx) > pw / 2) continue;
      v = hv * 0.6 + 0.004;
      // Joints every 22 px; the edge toward the door catches it.
      if (y % 22 === 0) v -= 0.004;
      if (Math.sign(door[0] - px) * dx > pw / 2 - 1.5) v += 0.01 * (1 - sink);
      break;
    }
    const batter = (y - dam.top) * 0.12;
    if (v === null && y >= dam.top && x >= dam.x0 - batter && x <= dam.x1 + batter) {
      v = hv * 0.7 + 0.003;
      if ((y - Math.round(dam.top)) % 4 === 0) v -= 0.004;
      if (slot(Math.round(x - dam.x0 + 400), Math.round(y - dam.top)) && yn < 0.42) v -= 0.014;
      // The crest: a lighter lip.
      if (y < dam.top + 1) v += 0.012;
      // The door: two wide, seven high, lit, with a spill on the ground before it.
      const ddx = x - door[0], ddy = door[1] - y;
      if (ddx >= 0 && ddx < 2 && ddy >= 0 && ddy < 7) return [0.19 - 0.012 * ddy, 1, 1];
      if (Math.abs(ddx - 0.5) <= 4 && ddy < 0 && ddy > -3) return [v + 0.035 * (1 - Math.abs(ddx - 0.5) / 5) * (1 + ddy / 3), 1, 1];
    }
    if (v === null) return null;
    return [v * (1 - sink) + hv * sink, 1, hw];
  });

  // Mid: stepped terraces on the left, a viaduct on arches across the upper left, and a stair rising leftward from
  // the right that stops in the air, a thin stringer under it. Darker than the far, lit on the door's side.
  const steps = [[-MARGIN, 0.3 * H], [0.06 * W, 0.34 * H], [0.11 * W, 0.39 * H], [0.155 * W, 0.45 * H], [0.195 * W, 0.52 * H], [0.23 * W, 0.6 * H]];
  const deck = { x0: 0.14 * W, x1: 0.6 * W, y0: 0.15 * H, y1: 0.18 * H };
  const piers = [0.14, 0.3, 0.45, 0.6].map((u) => u * W), pierW = 0.022 * W;
  const stair = { x0: 0.92 * W, y0: 0.62 * H, x1: 0.71 * W, y1: 0.3 * H };
  const mid = layer((x, y) => {
    const [hv, hw] = void_(x, y), yn = y / H;
    const sink = smooth(0.5, 0.8, yn);
    let v = null, lit = false;
    // Terraces: each step's top a lit line.
    for (let i = steps.length - 1; i >= 0; i--) {
      const [sx, sy] = steps[i], ex = i + 1 < steps.length ? steps[i + 1][0] : 0.27 * W;
      if (x >= sx && x < ex && y >= sy) { v = 0.032; lit = y < sy + 1; break; }
    }
    // The viaduct: deck, piers, round arches between them.
    if (v === null && x >= deck.x0 - pierW / 2 && x <= deck.x1 + pierW / 2 && y >= deck.y0) {
      const onDeck = y <= deck.y1;
      const pier = piers.some((p) => Math.abs(x - p) <= pierW / 2);
      let under = false;
      for (let i = 0; i + 1 < piers.length; i++) {
        const a = piers[i] + pierW / 2, b = piers[i + 1] - pierW / 2;
        if (x <= a || x >= b) continue;
        const cx = (a + b) / 2, rx = (b - a) / 2, ry = rx * 0.9;
        const e = ((x - cx) / rx) ** 2 + ((y - (deck.y1 + ry)) / ry) ** 2;
        under = y < deck.y1 + ry && e > 1 && y > deck.y1;
      }
      if (onDeck || pier || under) { v = 0.036; lit = onDeck && y < deck.y0 + 1; }
    }
    // The stair: a run of 2 x 2 px steps on a stringer 3 px deep, ending at its top in nothing.
    if (v === null && x >= stair.x1 && x <= stair.x0) {
      const t = (stair.x0 - x) / (stair.x0 - stair.x1), line = stair.y0 + (stair.y1 - stair.y0) * t;
      const tread = line - ((x - stair.x1) % 2);
      if (y >= tread && y <= line + 4) { v = 0.04; lit = y < tread + 1; }
      // Two thin legs from the stringer into the fog.
      if (v === null && (Math.abs(x - (0.85 * W)) < 1 || Math.abs(x - (0.78 * W)) < 1) && y > line + 4) v = 0.034;
    }
    if (v === null) return null;
    if (lit) v += 0.014;
    return [v * (1 - sink) + hv * 0.8 * sink, 1, lit ? hw * 0.6 : 0];
  });

  // Haze over the abyss and a thinner band higher, in slow wisps; periodic in x so it wraps as it drifts.
  const n1 = noise1(rand, 9), n2 = noise1(rand, 23);
  const haze = layer((x, y) => {
    const u = (x + MARGIN) / LW;
    const low = Math.exp(-(((y - 0.6 * H) / (0.09 * H)) ** 2)), high = Math.exp(-(((y - 0.33 * H) / (0.05 * H)) ** 2));
    const a = (0.7 * low + 0.25 * high) * (0.25 + 0.6 * n1(u * 9) + 0.3 * n2(u * 23));
    if (a < 0.03) return null;
    const [hv, hw] = void_(x, y);
    return [hv * 1.12 + 0.02, Math.min(a, 0.7), hw];
  }, { wide: true });

  // Near: the ceiling's slab with deep beams hanging from it, and a pillar at the left edge, nearly black, its right
  // edge lit.
  const beams = [0.1, 0.32, 0.56, 0.8].map((u) => u * W), beamW = 0.035 * W;
  const near = layer((x, y) => {
    const yn = y / H;
    const slab = yn < 0.045, beam = yn < 0.1 && beams.some((b) => Math.abs(x - b) <= beamW / 2);
    const pillar = x < 0.055 * W;
    if (!slab && !beam && !pillar) return null;
    let v = 0.013;
    if (beam && !slab && yn > 0.1 - 1.5 / H) v += 0.01;
    if (slab && yn > 0.045 - 1.5 / H && !pillar) v += 0.008;
    if (pillar && x > 0.055 * W - 1.5) v += 0.016 * (1 - smooth(0.4, 0.9, yn));
    return [v, 1, 0];
  });

  const sky = layer((x, y) => { const [v, w] = void_(x, y); return [v, 1, w]; });
  return [[sky, 0.5], [far, 1.5], [mid, 3.5], [haze, 5, DRIFT], [near, 9]];
}

// The state of the one backdrop on the page.
let st = null;
const target = { x: 0, y: 0 };
const pos = { x: 0, y: 0 };
globalThis.jpBackdrop = { on: false, series: [], pos, target };

addEventListener('pointermove', (e) => {
  if (!st) return;
  const r = st.view.getBoundingClientRect();
  target.x = clamp((e.clientX - (r.left + r.width / 2)) / (r.width / 2), -1, 1);
  target.y = clamp((e.clientY - (r.top + r.height / 2)) / (r.height / 2), -1, 1);
  wake();
});
// The pointer gone from the window: back to rest.
addEventListener('pointerout', (e) => { if (!e.relatedTarget) { target.x = 0; target.y = 0; wake(); } });
addEventListener('blur', () => { target.x = 0; target.y = 0; wake(); });

let running = false, lastT = 0;
function wake() {
  if (running || !st || !st.motion) return;
  running = true; lastT = performance.now();
  requestAnimationFrame(tick);
}
function tick(now) {
  if (!st || !st.box.isConnected) { running = false; return; }
  const c0 = performance.now();
  const dt = Math.min(0.1, (now - lastT) / 1000);
  lastT = now;
  const k = 1 - Math.exp(-dt / EASE_S);
  pos.x += (target.x - pos.x) * k; pos.y += (target.y - pos.y) * k;
  if (Math.abs(target.x - pos.x) < 1e-4 && Math.abs(target.y - pos.y) < 1e-4) { pos.x = target.x; pos.y = target.y; }
  place(now / 1000);
  const s = globalThis.jpBackdrop.series;
  s.push([+now.toFixed(1), +target.x.toFixed(4), +target.y.toFixed(4), +pos.x.toFixed(4), +pos.y.toFixed(4), st.shift.map(([x]) => x), +(performance.now() - c0).toFixed(3)]);
  if (s.length > SERIES) s.splice(0, s.length - SERIES);
  // The haze drifts for good; without it the loop sleeps once the pointer's offset has settled.
  running = st.drift || pos.x !== target.x || pos.y !== target.y;
  if (running) requestAnimationFrame(tick);
}

// Each layer's transform for the eased pointer and the drift, snapped to device pixels; set only when it moved.
function place(t) {
  const { k, layers, els, dpr } = st;
  layers.forEach(([c, par, drift], i) => {
    let x = -pos.x * par * k, y = -pos.y * par * k * 0.6;
    if (drift && st.drift) x -= ((t * drift) % (c.width / 2)) * k;
    x = Math.round(x * dpr) / dpr; y = Math.round(y * dpr) / dpr;
    const key = `${x},${y}`;
    st.shift[i] = [x, y];
    if (els[i].dataset.at === key) return;
    els[i].dataset.at = key;
    els[i].style.transform = `translate(${x}px, ${y}px)`;
  });
}

// Lays the backdrop under `canvas` for a GPU `view` of W x H play pixels, or takes it away (no view, or not wanted).
// Returns whether it is on.
export function attach(canvas, view, W, H) {
  st?.box.remove();
  st = null;
  globalThis.jpBackdrop.on = false;
  if (!view || !WANTED || !view.clear_air(true)) return false;
  const holder = canvas.parentElement;
  holder.style.isolation = 'isolate';
  const box = document.createElement('div');
  box.className = 'backdrop';
  box.style.cssText = 'position:absolute;overflow:hidden;z-index:-1;pointer-events:none';
  const t0 = performance.now();
  const layers = build(Math.round(W), Math.round(H));
  // Each layer a div with its canvas as the background image, so the pane holds no canvas but the engine's and its
  // overlay (the tools find the view as the pane's canvas).
  const els = layers.map(([c]) => {
    const e = document.createElement('div');
    e.style.cssText = `position:absolute;left:0;top:0;image-rendering:pixelated;will-change:transform;background:url(${c.toDataURL()}) 0 0 / 100% 100%`;
    box.append(e);
    return e;
  });
  holder.prepend(box);
  st = { box, view: canvas, layers, els, W, H, k: 1, dpr: 1, shift: layers.map(() => [0, 0]), motion: motion(), drift: motion() };
  st.ms = performance.now() - t0;
  const fit = () => {
    if (!st || st.box !== box) return;
    st.k = canvas.clientWidth / W;
    st.dpr = devicePixelRatio || 1;
    box.style.left = `${canvas.offsetLeft + canvas.clientLeft}px`; box.style.top = `${canvas.offsetTop + canvas.clientTop}px`;
    box.style.width = `${canvas.clientWidth}px`; box.style.height = `${canvas.clientHeight}px`;
    els.forEach((e, i) => {
      const c = layers[i][0];
      e.style.width = `${c.width * st.k}px`; e.style.height = `${c.height * st.k}px`;
      e.style.left = e.style.top = `${-MARGIN * st.k}px`;
      delete e.dataset.at;
    });
    place(performance.now() / 1000);
  };
  new ResizeObserver(fit).observe(canvas);
  fit();
  globalThis.jpBackdrop.on = true;
  globalThis.jpBackdrop.buildMs = st.ms;
  wake();
  return true;
}

export const on = () => !!st;

// Paints the backdrop as it stands into `g`, w x h over the view, for a still that shows what was on screen; the
// old air colour when there is none.
export function under(g, w, h) {
  if (!st) return;
  const s = w / st.W, k = st.k || 1;
  g.save();
  g.imageSmoothingEnabled = false;
  st.layers.forEach(([c], i) => g.drawImage(c, (st.shift[i][0] / k - MARGIN) * s, (st.shift[i][1] / k - MARGIN) * s, c.width * s, c.height * s));
  g.restore();
}
