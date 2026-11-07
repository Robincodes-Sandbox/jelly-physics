// A cold valley beneath a broken sky (#177), and since #235 the same valley at every world scale, one place seen through
// one camera (kit.js) as it backs off and climbs: at x1 a snowfield among rocks with the ranges beyond, at x10 the
// ranges across the valley, at x100 range after range from a couple of hundred metres up, each paler than the last, at
// x1000 from over two kilometres, the near range below, a sea of valley cloud and the far ranges going down to a horizon
// the earth's curve lowers. The land is a height field in metres, marched column by column (the 'voxel space' way:
// each sample fills the rows between its top and what is already drawn), lit from the upper left, snow where it lies,
// and the air takes contrast away by Koschmieder's law. The stones afloat keep their real size and shrink with the
// rest. The sky and the snow move; everything else is painted once a scale.
import { MARGIN, mulberry, smooth, clamp, noise1, painter, sheet, wind, camera, haze, vnoise, fbm, hash } from './kit.js';
import { churn, snow } from './weather.js';

const SEED = 177;
const LOOK = { cold: [0.86, 0.95, 1.1], pale: [1, 1.02, 1.06] };
const colour = (v, t) => LOOK.cold.map((c, i) => v * (c + (LOOK.pale[i] - c) * t));
const mix = (a, b, k) => a + (b - a) * k;

// The land, metres from the sandbox: Zw beyond the play plane, X across, heights above the valley floor. Ranges lie
// across the view at real distances with real relief (the Alps and the Rockies stand 1-3 km over their valleys): low
// hills 3.6 km off, the main range 9.5 km, then ranges at 27, 55 and 100 km, each wandering by `swing` along its length.
// Each range has its passes, low cols along it (`pass` of its relief at the lowest), where the next shows through.
const RANGES = [
  { Z: 3600, w: 700, relief: 260, swing: 700, pass: 0.15 },
  { Z: 9500, w: 2400, relief: 2000, swing: 1800, pass: 0.3 },
  { Z: 27000, w: 6000, relief: 2600, swing: 5000, pass: 0.35 },
  { Z: 55000, w: 10000, relief: 2900, swing: 9000, pass: 0.45 },
  { Z: 100000, w: 16000, relief: 3100, swing: 14000, pass: 0.6 },
];
// Summits a few kilometres apart, their ridges drawn out across the view by `stretch`, sharp-topped (ridged noise,
// Musgrave 1994) down to a metre, on a massif a third of the range's relief: alpine flanks run 30-40 degrees on
// average, 2 km of relief over 3-4 km.
const RIDGE = { lambda: 3500, stretch: 0.55, finest: 1, mass: 0.3, peaks: 0.95 };
// The valley floor rolls 70 m over a couple of kilometres, scree and moraine showing through its snow, a braided
// stream's channels across it; near the sandbox, rounded outcrops up to 4 m among scattered boulders 0.4-2.2 m across,
// a moraine's, and the snow's wind ripples (sastrugi) a few centimetres high.
const FLOOR = { relief: 70, lambda: 1800 };
const NEAR = { crag: 4, lambda: 22, from: 8, to: 170 };
const BOULDER = { cell: 4.5, r: [0.4, 2.2], p: 0.3 };
const STREAM = { Z: 1300, swing: 380, wave: 1700, width: 9, braid: 60 };
// Spruce wood on the valley floor and the low slopes, dark through the snow: stands about a kilometre across up to 450 m over
// the floor, its canopy 22 m (subalpine Norway spruce stands run 20-30 m), from 700 m out.
const WOOD = { size: 800, above: 450, height: 22, from: 700 };
// Snow lies on slopes under about 40 degrees (steeper sheds as sloughs; McClung and Schaerer, The Avalanche Handbook),
// down to the valley in this cold; rock shows on faces and where the wind has scoured a crest.
const SNOW = { line: 900, ny: 0.84 };
// The air. A cold valley's haze, 70 km at the floor (clear winter air over snow; 'excellent' is over 50 km on the WMO
// scale), its aerosol thinning over a 1.2 km scale height; above it clean alpine air at 200 km, toward the 330 km a
// pure Rayleigh atmosphere allows at 550 nm (Bohren and Clothiaux, 2006). So the ranges at 12, 27, 55 and 100 km keep
// about 50, 20, 5 and 1 % of their contrast seen along the floor, more seen from above: they fade layer by layer.
const VALLEY = { V0: 70000, V1: 200000, Hs: 1200, y0: 0 };
const through = haze(VALLEY);
// Valley cloud, a stratus deck lying in the low ground past 2 km with its top near 700 m, seen as a sea from above
// once the camera is over it; from below it is the mist bands across the ranges' feet.
const CLOUD = { top: 700, from: 2000, size: 9000 };
// The light, toward the upper left and a little behind the eye.
const SUN = (() => { const l = [-0.62, 0.6, -0.5], n = Math.hypot(...l); return l.map((v) => v / n); })();
// The stones afloat, given as the x1 view frames them (play px of a 408 x 224 view, so the old composition stands) and
// their real distance, which fixes their real size: the nearest 7 m tall at 60 m, the farthest 110 m at 1.6 km; and
// two great ones far over the main range. Bob in play px at x1, period in seconds.
const STONES = [
  { x: 0.19, y: 0.16, w: 5, h: 20, Z: 900, phase: 0 },
  { x: 0.76, y: 0.09, w: 9, h: 30, Z: 1600, shape: 'pierced', phase: 2 },
  { x: 0.36, y: 0.34, w: 10, h: 32, Z: 160, shape: 'pierced', phase: 1 },
  { x: 0.82, y: 0.4, w: 7, h: 30, Z: 220, shape: 'shard', phase: 3 },
  { x: 0.57, y: 0.15, w: 17, h: 54, Z: 60, shape: 'seam', phase: 4 },
  { x: 0.08, y: 0.06, w: 4, h: 15, Z: 9000, shape: 'seam', phase: 5 },
  { x: 0.93, y: 0.2, w: 3, h: 9, Z: 21000, phase: 6 },
];
const ZMAX = 3.2e5;

// The horizon's row: mid-view in the valley, lifting as the camera climbs so more land lies below it.
const horizon = (H, u) => H * (0.5 - 0.05 * smooth(1, 2, u) - 0.15 * smooth(2, 3, u));

// Ridged multifractal (Musgrave): each octave's sharp crest weighted by the one before, so valleys stay smooth and
// crests rough. `oct` may be fractional: the last octave fades in, so the detail a pixel can hold comes and goes
// smoothly with distance. About 0.3 on average, 0.9 at the 95th percentile, never over 1.4.
function ridged(x, y, s, oct) {
  let sum = 0, amp = 1, w = 1;
  const n = Math.ceil(oct);
  for (let o = 0; o < n; o++) {
    // Value noise sits near its middle, so its crest (the 0.5 contour) is narrowed 1.6 times to leave valleys.
    let r = Math.max(0, 1 - 1.6 * Math.abs(2 * vnoise(x, y, s + o * 131) - 1));
    r *= r * w;
    w = clamp(r * 1.7, 0, 1);
    sum += r * amp * (o === n - 1 ? oct - o : 1);
    amp *= 0.5; x *= 2.03; y *= 2.03;
  }
  return sum / 1.3;
}
const octaves = (lambda, px, finest = 0) => clamp(Math.log2(lambda / Math.max(2 * px, finest)), 0.01, 16);

export function build(W, H, m = 0.015) {
  const rand = mulberry(SEED), paint = painter(W, H, colour);
  const u0 = Math.log10(m / 0.015);
  const cam = camera(W, H, m, horizon(H, u0)), cam1 = camera(W, H, 0.015, horizon(H, 0));
  const { f, D0, h, hor, cx, u } = cam;

  // The sky by elevation: darkest overhead, brightest at the horizon (the old view's 0.25 to 0.42), and the air below
  // it, what a long sight line over the land ends in.
  const skyV = (y) => { const e = (hor - y) / f; return e > 0 ? 0.42 - 0.17 * smooth(0, 0.26, e) : 0.42 - 0.08 * smooth(0, 0.4, -e); };

  // The land's height at (X, Zw), with the detail a pixel `px` metres across can show.
  const crest = (X, R) => R.Z + R.swing * (2 * fbm(X / (4 * R.w) + R.Z, 0.5, SEED + 3, 2) - 1);
  function relief(X, Zw) {
    let e = 0;
    for (const R of RANGES) {
      const d = (Zw - crest(X, R)) / R.w;
      if (d * d < 9) e = Math.max(e, R.relief * Math.exp(-d * d) * mix(R.pass, 1, smooth(0.3, 0.7, fbm(X / (2.2 * R.w), R.Z, SEED + 20, 2))));
    }
    return e;
  }
  // An upper bound on the height at Zw, whatever X: what the march tests before it evaluates the land.
  function bound(Zw) {
    let e = 0;
    for (const R of RANGES) { const d = Math.max(0, Math.abs(Zw - R.Z) - R.swing) / R.w; e = Math.max(e, R.relief * Math.exp(-d * d)); }
    return (RIDGE.mass + 1.4 * RIDGE.peaks) * e + FLOOR.relief + WOOD.height + (Zw < NEAR.to ? NEAR.crag + 2 : 0) + (Zw > CLOUD.from ? CLOUD.top + 200 : 0);
  }
  const near = (Zw) => smooth(NEAR.from, NEAR.from + 12, Zw) * (1 - smooth(NEAR.to * 0.5, NEAR.to, Zw));
  function boulders(X, Zw) {
    const i0 = Math.floor(X / BOULDER.cell), j0 = Math.floor(Zw / BOULDER.cell);
    let top = 0;
    for (let dj = -1; dj <= 1; dj++) for (let di = -1; di <= 1; di++) {
      const i = i0 + di, j = j0 + dj;
      if (hash(i, j, SEED + 40) > BOULDER.p) continue;
      const r = mix(...BOULDER.r, hash(i, j, SEED + 41) ** 2);
      const bx = (i + 0.5 + 0.6 * (hash(i, j, SEED + 42) - 0.5)) * BOULDER.cell, bz = (j + 0.5 + 0.6 * (hash(i, j, SEED + 43) - 0.5)) * BOULDER.cell;
      const d = 1 - ((X - bx) ** 2 + (Zw - bz) ** 2) / (r * r);
      if (d > 0) top = Math.max(top, r * 0.75 * Math.sqrt(d) * (0.85 + 0.3 * vnoise(X / 0.3, Zw / 0.3, i * 7 + j)));
    }
    return top;
  }
  // Valley cloud seen from above: its coverage grows as the camera climbs past its top, so it comes in as patches.
  const above = smooth(CLOUD.top * 1.1, CLOUD.top * 2.2, h);
  function cloudTop(X, Zw) {
    if (!above || Zw < CLOUD.from) return -Infinity;
    const c = fbm(X / CLOUD.size, Zw / (0.7 * CLOUD.size), SEED + 50, 3) + 0.25 * smooth(CLOUD.from, 3 * CLOUD.from, Zw) - 0.25;
    if (c < 0.62 - 0.22 * above) return -Infinity;
    const th = 0.62 - 0.22 * above;
    // A stratocumulus top is nearly level, billowed up to a hundred metres over a few hundred, its edge falling off quickly.
    const k = smooth(th, th + 0.15, c);
    return k * (CLOUD.top + 150 * (fbm(X / 350, Zw / 260, SEED + 52, 3) - 0.3)) + 25 * vnoise(X / 500, Zw / 500, SEED + 51);
  }
  // `along` is the march's step: ridges narrower along the view than two steps would alias column by column, so the
  // octaves stop there as they stop at two pixels across it.
  let wooded = 0, along = 0;
  function land(X, Zw, px) {
    let y = FLOOR.relief * (fbm(X / FLOOR.lambda, Zw / FLOOR.lambda, SEED + 1, clamp(Math.ceil(octaves(FLOOR.lambda, px)), 1, 6)) - 0.45) * smooth(20, 700, Zw);
    const e = relief(X, Zw);
    if (e > 1) y += e * (RIDGE.mass + RIDGE.peaks * ridged(X / RIDGE.lambda, Zw / (RIDGE.lambda * RIDGE.stretch), SEED + 2, Math.min(octaves(RIDGE.lambda, px, RIDGE.finest), octaves(RIDGE.lambda * RIDGE.stretch, along / 2))));
    if (Zw < NEAR.to && px < 1.5) {
      const n = near(Zw);
      if (n > 0) {
        const o = fbm(X / NEAR.lambda, Zw / NEAR.lambda, SEED + 4, 3);
        if (o > 0.56) y += NEAR.crag * n * smooth(0.56, 0.74, o) * (0.85 + 0.3 * (px < 0.3 ? fbm(X / 1.3, Zw / 1.3, SEED + 5, 2) : 0.5));
      }
      if (px < 0.4) y += boulders(X, Zw);
      if (px < 0.08) y += 0.05 * vnoise(X / 5 + Zw / 9, Zw / 0.45, SEED + 11);
    }
    wooded = 0;
    if (Zw > WOOD.from && y < WOOD.above) {
      const k = smooth(0.53, 0.58, fbm(X / WOOD.size, Zw / (0.8 * WOOD.size), SEED + 30, 3) + 0.1 * (1 - smooth(WOOD.from, 3 * WOOD.from, Zw)) * -1) * (1 - smooth(WOOD.above * 0.6, WOOD.above, y));
      if (k > 0) { wooded = k; y += WOOD.height * k * (0.8 + 0.4 * (px < 4 ? vnoise(X / 5, Zw / 5, SEED + 31) : 0.5)); }
    }
    return y;
  }

  // The march. Per column, out from the play plane, a step a fraction of the distance (under a pixel's rise for the
  // rows below the horizon); a sample whose top clears what is drawn fills the rows down to it. Each pixel keeps its
  // distance, for the stones' occlusion and the parallax bands.
  const LW = W + 2 * MARGIN, LH = H + 2 * MARGIN;
  const val = new Float32Array(LW * LH), tin = new Float32Array(LW * LH), dist = new Float32Array(LW * LH).fill(Infinity);
  const STEP = 0.006;
  for (let col = 0; col < LW; col++) {
    const x = col - MARGIN, dir = (x - cx) / f;
    // A sample that would fill more than a couple of rows at once has stepped onto a face: go back and halve the step
    // (up to 16 times finer) so the face is drawn from its own samples, not one colour; the step relaxes after.
    let ytop = LH - MARGIN, Z = D0, Zp = D0, fine = 1;
    while (Z < ZMAX && ytop > -MARGIN) {
      const Zw = Z - D0, dZ = Math.max(0.02, Z * STEP);
      along = dZ;
      if (cam.sy(bound(Zw), Z) >= ytop) { Zp = Z; Z += dZ * fine; fine = Math.min(1, fine * 2); continue; }
      const X = dir * Z, px = Z / f;
      const g = land(X, Zw, px), wood = wooded, c = cloudTop(X, Zw), Y = Math.max(g, c);
      const yt = cam.sy(Y, Z);
      if (yt < ytop - 2.5 && fine > 1 / 16 && Z > Zp) { fine /= 2; Z = Zp + (Z - Zp) / 2; continue; }
      if (yt < ytop) {
        const cloud = c > g;
        const e = Math.max(0.05, 1.5 * px);
        const ht = (a, b) => (cloud ? Math.max(land(a, b, px), cloudTop(a, b)) : land(a, b, px));
        const hx = (ht(X + e, Zw) - Y) / e, hz = (ht(X, Zw + e) - Y) / e;
        const ny = 1 / Math.sqrt(1 + hx * hx + hz * hz), foot = Math.max(px, (Z * Z) / (f * Math.max(1, h - Y)));
        const lit = clamp((-hx * SUN[0] + SUN[1] - hz * SUN[2]) * ny, 0, 1);
        let v, t;
        if (cloud) { v = 0.56 + 0.2 * lit; t = 1; }
        else {
          const scour = vnoise(X / 90, Zw / 90, SEED + 6) - 0.5;
          // Snow on the gentler ground, mottled at a scale a pixel resolves, rock on the faces.
          const mottle = vnoise(X / Math.max(2, 8 * px), Zw / Math.max(2, 8 * px), SEED + 7) - 0.5;
          const snowy = ny > SNOW.ny - 0.22 * smooth(SNOW.line, SNOW.line + 1500, Y) + 0.12 * scour + 0.16 * mottle;
          // On the floor: patches of scree through the snow, and the stream's dark channels.
          const floor = Y < 160 && Zw > 40;
          const sz = Zw - (STREAM.Z + STREAM.swing * Math.sin(X / STREAM.wave + 0.7) + 0.3 * STREAM.swing * Math.sin(X / (0.41 * STREAM.wave) + 2.1));
          // A pixel's footprint along the view (`foot`) widens what it must not fall between.
          const braid = floor && !wood && (foot < 8 ? Math.abs(sz) < STREAM.braid && Math.abs(Math.sin(sz / 11 + 3 * vnoise(X / 120, 0, SEED + 12))) * STREAM.braid / 2 < STREAM.width / 2 + px : Math.abs(sz) < STREAM.width / 2 + foot / 2);
          const scree = floor && foot < 5 && fbm(X / 45, Zw / 30, SEED + 13, 3) > 0.7;
          if (wood > 0.3) {
            // The spruce, near black, dusted with snow on the lit side.
            const dust = vnoise(X / Math.max(3, 2 * px), Zw / Math.max(3, 2 * px), SEED + 32);
            v = 0.05 + 0.05 * lit + 0.1 * smooth(0.55, 0.8, dust) * lit; t = 0.12;
          }
          else if (braid) { v = 0.12 + 0.04 * lit; t = 0.0; }
          else if (snowy && !scree) { v = 0.3 + 0.46 * lit + 0.02 * (vnoise(X / 7, Zw / 7, SEED + 8) - 0.5); t = 0.35 + 0.5 * lit; }
          else if (scree) { v = (0.2 + 0.14 * lit) * (0.85 + 0.3 * vnoise(X / 6, Zw / 6, SEED + 15)); t = 0.2; }
          else {
            // Rock, banded by its strata a few metres and some tens of metres thick, the fine ones where a pixel holds them.
            const strata = 0.8 + 0.25 * vnoise(X / 300, Y / 60, SEED + 9) + (px < 1.5 ? 0.2 * vnoise(X / 25, Y / 4, SEED + 10) - 0.1 : 0);
            v = (0.06 + 0.2 * lit) * strata; t = 0.1;
          }
        }
        const T = through(Z, h, Y), a = skyV(yt);
        v = v * T + a * (1 - T); t = t * T + 0.5 * (1 - T);
        for (let y = Math.max(Math.ceil(yt), -MARGIN); y < ytop; y++) {
          const i = (y + MARGIN) * LW + col;
          val[i] = v; tin[i] = t; dist[i] = Z;
        }
        ytop = Math.max(Math.ceil(yt), -MARGIN);
      }
      Zp = Z; Z += dZ * fine; fine = Math.min(1, fine * 2);
    }
  }

  // The sky, every pixel (an underlay for the parallax), then the land in bands by distance, each nearer band a subset
  // of the farther so a layer sliding over another shows the same place. A band's parallax is its pixels' own, the
  // median distance of what it alone shows.
  const sky = paint((x, y) => [skyV(y), 1, 0.5]);
  const BANDS = [Infinity, 40, 7, 3, 1.6].map((b) => b * D0);
  const bands = BANDS.map(() => sheet(W, H, colour)), own = BANDS.map(() => []);
  for (let i = 0; i < val.length; i++) {
    const Z = dist[i];
    if (Z === Infinity) continue;
    const x = (i % LW) - MARGIN, y = ((i / LW) | 0) - MARGIN;
    let last = 0;
    for (let b = 0; b < BANDS.length; b++) if (Z < BANDS[b]) { bands[b].over(x, y, val[i], 1, tin[i]); last = b; }
    if ((i & 3) === 0) own[last].push(Z);
  }
  const median = (a) => { if (!a.length) return Infinity; a.sort((p, q) => p - q); return a[a.length >> 1]; };
  const bandPar = own.map((a, b) => Math.min(cam.par(median(a)), cam.par(b ? BANDS[b] : 7 * D0)));

  // The stones, each its own layer so it can bob, at its real size and distance, hidden where the land is nearer.
  const stones = STONES.map((s, k) => {
    const Z1 = s.Z, k1 = f / Z1;
    const X = (s.x * W + s.w / 2 - cam1.cx) / k1, Ytop = cam1.h - (s.y * H - cam1.hor) / k1;
    const wm = s.w / k1, hm = s.h / k1, bobM = (1.5 + rand() * 1.5) / k1, period = 6 + rand() * 5;
    const Z = D0 + Z1 - cam1.D0, kk = f / Z, w = wm * kk, hh = hm * kk;
    if (hh < 1.2) return null;
    const left = cam.sx(X, Z) - w / 2, top = cam.sy(Ytop, Z), T = through(Z, h, Ytop - hm / 2);
    const x0 = Math.floor(left), y0 = Math.floor(top), cw = Math.ceil(w + 3), ch = Math.ceil(hh + 2);
    const edge = noise1(rand, 37);
    const c = paint((px, py) => {
      const sx = x0 + px, sy = y0 + py, li = (sy + MARGIN) * LW + sx + MARGIN;
      if (sx >= -MARGIN && sx < W + MARGIN && sy >= -MARGIN && sy < H + MARGIN && dist[li] < Z) return null;
      const fx = px + x0 - left, fy = py + y0 - top, yy = fy / hh, shear = (yy - 0.5) * 2 * Math.min(1, w / 8);
      const lft = s.shape === 'shard' ? yy * w * 0.42 : shear + (w > 4 ? 1 : 0), rgt = s.shape === 'shard' ? w - yy * w * 0.42 : w - (w > 4 ? 2 : 0) + shear;
      if (fx < lft - 0.5 || fx > rgt + 0.5 || fy < 0 || fy > hh) return null;
      if (s.shape === 'pierced' && w > 5 && fx > w * 0.36 && fx < w * 0.7 && yy > 0.25 && yy < 0.53) return null;
      let v = 0.07 + (fx < lft + 1.4 ? 0.065 : 0) + (fx > rgt - 2 ? -0.025 : 0) + 0.008 * edge(fy * 0.7);
      if (s.shape === 'seam' && w > 6 && Math.abs(fx - w * 0.58 - shear) < 0.5) v += 0.08;
      if (fy < Math.min(2, hh * 0.08 + 0.6)) v = 0.34;
      return [v * T + skyV(sy) * (1 - T), 1, 0.25 * T + 0.5 * (1 - T)];
    }, { w: cw, h: ch, x0: 0, y0: 0 });
    return { Z, layer: { c, x: x0, y: y0, par: cam.par(Z), bob: [bobM * kk, period, s.phase] } };
  }).filter(Boolean);

  // Mist lying in the valleys across the ranges' feet, two bands at the heights and distances of the valley cloud,
  // drifting; from above it is the cloud sea instead.
  const mistK = 1 - smooth(1.8, 2.6, u);
  const mistNoise = noise1(rand, 13);
  const bandA = cam.sy(CLOUD.top * 0.5, 9000), bandB = cam.sy(CLOUD.top * 0.15, 3500), sA = H * 0.035, sB = H * 0.02;
  const mist = mistK > 0.05 && paint((x, y) => {
    const band = Math.exp(-(((y - bandA) / sA) ** 2)) + 0.5 * Math.exp(-(((y - bandB) / sB) ** 2));
    return [skyV(y) * 1.05, mistK * Math.min(0.5, band * (0.22 + 0.3 * mistNoise(((x + MARGIN) * 13) / (W + 2 * MARGIN)))), 0.5];
  }, { wide: true });

  // Snow falling round the sandbox, at its real size: specks and then nothing as the camera backs off (weather.js).
  const flow = wind(rand, W, H, { breeze: 3, swirl: 13, gust: 8 });
  const far = snow(W, H, rand, flow, { n: 500, z0: 0, z1: 0.5, colour, cam, cam1 });
  const close = snow(W, H, rand, flow, { n: 160, z0: 0.5, z1: 1, colour, cam, cam1 });

  const ordered = [];
  const put = (Z, l) => l && ordered.push([Z, l]);
  put(Infinity, { c: sky, par: Math.min(0.2, 0.5 * bandPar[0]) });
  put(Infinity, churn(W, H, rand, { colour, base: skyV, hor, par: Math.min(0.4, bandPar[0]) }));
  bands.forEach((s, b) => put(BANDS[b] * 0.999, { c: s.canvas(), par: bandPar[b] }));
  for (const s of stones) put(s.Z, s.layer);
  put(9000, mist && { c: mist, par: cam.par(9000), drift: 0.45 });
  put(far ? far.Z : 0, far);
  put(close ? close.Z : 0, close);
  // Back to front; a band sits at its near edge, so a stone farther than that edge comes before it.
  ordered.sort((a, b) => b[0] - a[0]);
  return ordered.map(([, l]) => l);
}
