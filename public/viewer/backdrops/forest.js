// A quiet old forest (#177), and since #235 the same forest at every world scale, one place seen through one camera
// (kit.js) as it backs off and climbs: at x1 in among the trunks, pale ones going into a glade's mist; at x10 a stand
// seen whole across that glade; at x100 the canopy from 200 m up, crowns and clearings; at x1000 from 2.7 km, the
// forest in patches among fields, a river, and the coast. Everything has its real size at its real distance, and the
// air takes contrast away by Koschmieder's law. Only the falling leaves redraw, or from above the canopy, gusts
// running through the crowns.
import { MARGIN, mulberry, smooth, clamp, noise1, tile, painter, sheet, wind, camera, haze, hash, vnoise, fbm } from './kit.js';
import { leaves } from './leaves.js';

const SEED = 17704;
const LOOK = { shade: [0.78, 1, 0.92], light: [1.35, 1.12, 0.7], base: 0.065, mist: 0.29 };
// Tint runs from shade (0) to the low sun (1); below 0 it cools toward the sky, for water and distant air.
const colour = (v, t) => LOOK.shade.map((c, i) => Math.max(0, v * (c + (LOOK.light[i] - c) * t)));
const mix = (a, b, k) => a + (b - a) * k;
const TEX = { w: 256, h: 128, canopyCells: 9, barkKnots: 127 };

// The trees, metres. A mature temperate stand: stems 0.3-1 m at breast height, 20-35 m tall, crowns 5-15 m across
// over the top 40-55 % of the stem; one to a jittered 6.5 m cell, about 240 stems a hectare (old oak and beech woods
// run 150-400). Lower limbs die back and stay as bare branches.
const TREE = { cell: 6.5, dbh: [0.3, 1], height: [20, 35], crown: [2.5, 7.5], base: [0.45, 0.6] };
// What is too far to draw tree by tree is a slab of foliage between these heights.
const SLAB = [14, 29];
// Trees are drawn one by one while a crown spans this many pixels.
const CROWN_PX = 2.5;
// The land, metres from the sandbox: a glade opens ahead (the pale clearing at x1, the stand seen across it at x10),
// clearings 30-150 m, the forest in patches kilometres wide with fields between, a lowland river 180 m wide about
// 2.5 km off, and the coast about 11 km off.
const GLADE = { X: -8, Z: 135, rx: 80, rz: 110, keep: 0.12 };
const RIVER = { Z: 2500, swing: 520, wave: 2300, width: 180, bank: 35 };
const COAST = { Z: 11000, swing: 2200, beach: 90 };
// The air. Ground fog under the crowns, 350 m visibility at the floor (fog by the WMO's measure, under 1 km), thinning
// over 8 m above 2 m: radiation fog pools in the still air of the trunk space. Above, the day's haze, 30 km at the
// ground ('very good' on the WMO scale), its aerosol thinning with a 1.2 km scale height, a boundary layer's.
const FOG = { V0: 350, Hs: 8, y0: 2 }, DAY = { V0: 30000, Hs: 1200 };
const fog = haze({ ...FOG, V1: Infinity }), dayHaze = haze({ ...DAY, V1: Infinity });
const through = (Z, ya, yb) => fog(Z, ya, yb) * dayHaze(Z, ya, yb);
// Wind over the canopy (seen from above): about Beaufort 4, 6 m/s; gusts as patches tens of metres across carried
// with it, the paler leaf undersides turning up as they pass (the waving of a canopy or a crop field, 'honami').
const GUST = { U: 6, size: 55, crowns: 700 };

// The horizon's row: mid-view in the wood, lifting as the camera climbs so there is more land below it.
const horizon = (H, u) => H * (0.5 - 0.32 * smooth(1, 3, u));

export function build(W, H, m = 0.015) {
  const rand = mulberry(SEED), paint = painter(W, H, colour), unit = W / 400;
  const cam = camera(W, H, m, horizon(H, Math.log10(m / 0.015))), cam1 = camera(W, H, 0.015, horizon(H, 0));
  const { f, D0, h, hor, cx, u } = cam;
  const canopy = tile(rand, TEX.w, TEX.h, TEX.canopyCells, 4, 0.55), bark = noise1(rand, TEX.barkKnots);
  const grain = (x, y) => canopy[(((Math.floor(y) % TEX.h) + TEX.h) % TEX.h) * TEX.w + ((Math.floor(x) % TEX.w) + TEX.w) % TEX.w];
  // How far the eye is over the crowns, 0 in among the trunks to 1 well above them.
  const above = smooth(SLAB[1] - 3, SLAB[1] + 25, h);

  // The land.
  const riverZ = (X) => RIVER.Z + RIVER.swing * Math.sin(X / RIVER.wave + 1.3) + 0.4 * RIVER.swing * Math.sin(X / (0.37 * RIVER.wave) + 0.4);
  const coastZ = (X) => COAST.Z + COAST.swing * (2 * fbm(X / 9000, 3.7, SEED + 5, 3) - 1);
  // 0 land, 1 river, 2 sea, 3 beach, 4 river bank.
  function water(X, Zw) {
    const c = Zw - coastZ(X);
    if (c > -COAST.beach) return c > 0 ? 2 : 3;
    const r = Math.abs(Zw - riverZ(X)) - RIVER.width / 2;
    return r < 0 ? 1 : r < RIVER.bank ? 4 : 0;
  }
  function density(X, Zw) {
    if (water(X, Zw)) return 0;
    const patch = fbm(X / 2600, Zw / 2600, SEED + 1, 4) + 0.3 * Math.exp(-(X * X + Zw * Zw) / 4e6);
    let d = smooth(0.46, 0.5, patch);
    if (d === 0) return 0;
    d *= 1 - smooth(0.63, 0.69, fbm(X / 85, Zw / 85, SEED + 2, 3));
    const g = Math.exp(-(((X - GLADE.X) / GLADE.rx) ** 2) - (((Zw - GLADE.Z) / GLADE.rz) ** 2));
    return d * (1 - (1 - GLADE.keep) * smooth(0.25, 0.6, g));
  }
  function tree(i, j) {
    const r = (k) => hash(i, j, SEED + k);
    const X = (i + 0.15 + 0.7 * r(1)) * TREE.cell, Zw = (j + 0.15 + 0.7 * r(2)) * TREE.cell;
    if (Zw < 0 || r(0) >= density(X, Zw)) return null;
    const height = mix(...TREE.height, r(3)), age = 0.55 * r(4) + (0.45 * (height - TREE.height[0])) / 15;
    return {
      X, Zw, height, dbh: mix(...TREE.dbh, age), crown: mix(...TREE.crown, 0.5 * r(5) + 0.5 * age),
      cb: height * mix(...TREE.base, r(6)), lean: (r(7) - 0.5) * 1.6, phase: r(8) * TEX.barkKnots, tone: 0.8 + 0.4 * r(9),
      warm: r(10) > 0.9 ? 0.45 : 0.1, value: 0.03 + 0.03 * r(11), seed: (r(12) * 1e6) | 0,
      limbs: Array.from({ length: r(14) < 0.45 ? 1 + ((r(13) * 3) | 0) : 0 }, (_, k) => ({ y: height * (0.12 + 0.3 * r(20 + k)), side: k % 2 ? -1 : 1, reach: 1.5 + 3.5 * r(30 + k), rise: 0.8 + 1.5 * r(40 + k) })),
    };
  }

  // The air a sight line ends in. Under the crowns, the wood's misty glow round the glade (the x1 look); over them the
  // open sky, brightest at the horizon. Tint likewise, from the wood's warm-lit mist to the sky's grey-blue.
  const airUnder = (x, y) => {
    const yn = (y - hor) / H + 0.5;
    return LOOK.base + LOOK.mist * Math.exp(-(((x / W - 0.43) / 0.45) ** 2) - (((yn - 0.45) / 0.35) ** 2));
  };
  // An overcast's undersides over the open sky, banded toward the horizon as clouds foreshorten.
  const airOver = (y, x = cx) => {
    const e = (hor - y) / f;
    if (e <= 0) return 0.31 + 0.25 * Math.max(e, -0.6);
    const deck = 0.88 + 0.24 * fbm(x / (40 + 900 * e), e * 60, SEED + 31, 3);
    return (0.31 - 0.4 * Math.min(e, 0.4)) * mix(1, deck, smooth(0, 0.04, e));
  };
  const air = (x, y) => mix(airUnder(x, y), airOver(y, x), above);
  const airTint = (y) => mix(0.2 + 0.45 * (1 - smooth(0, 0.75, (y - hor) / H + 0.5)), -0.12, above);
  const fogged = (v, t, x, y, Z, Y) => { const T = through(Z, h, Y); return [v * T + air(x, y) * (1 - T), t * T + airTint(y) * (1 - T)]; };

  // Trees are drawn one by one out to zInd, set by crown size and the fog; past it the slab. Above the canopy the
  // trees hand over to the slab's crown tops from the play plane on.
  const beta = (3.912 / FOG.V0) * Math.exp(-Math.max(0, h - FOG.y0) / FOG.Hs) + 3.912 / DAY.V0;
  const zFog = Math.log(30) / beta, zCrown = (f * TREE.crown[1] * 0.8) / CROWN_PX;
  const zInd = Math.max(D0, mix(Math.min(zCrown, Math.max(zFog, 250)), D0, above));

  // Per pixel: sky, ground, and the foliage slab, which from the play plane on backs the trees drawn one by one.
  // Written into sheets by distance, each nearer one a subset over the farther, so a layer sliding with the pointer
  // shows the same place beneath it.
  const BANDS = [Infinity, 7, 3]; // play-plane distances
  const sky = sheet(W, H, colour), grounds = BANDS.map(() => sheet(W, H, colour));
  const tops = []; // lit crown tops near enough to see the gusts in
  const ZMAX = 2.4e5;
  const cloudy = smooth(2, 2.8, u);
  // Cloud shadow on the land, from high enough to take in a cloud's worth of it.
  const cloud = (X, Zw) => (cloudy ? 1 - 0.38 * cloudy * smooth(0.52, 0.62, fbm(X / 3200 + 7, Zw / 2600, SEED + 15, 3)) : 1);
  // A crown top at (X, Zw): the nearest crown dome of the cells round it, lit from the upper left.
  function crownTop(X, Zw, dens) {
    const i0 = Math.floor(X / TREE.cell), j0 = Math.floor(Zw / TREE.cell);
    let best = 0, v = 0.016, t = 0.08;
    for (let dj = -1; dj <= 1; dj++) for (let di = -1; di <= 1; di++) {
      const i = i0 + di, j = j0 + dj;
      if (hash(i, j, SEED) >= dens) continue;
      const tx = (i + 0.15 + 0.7 * hash(i, j, SEED + 1)) * TREE.cell, tz = (j + 0.15 + 0.7 * hash(i, j, SEED + 2)) * TREE.cell;
      const r = mix(...TREE.crown, hash(i, j, SEED + 5));
      const nx = (X - tx) / r, nz = (Zw - tz) / r, d = nx * nx + nz * nz;
      if (d >= 1 || 1 - d <= best) continue;
      best = 1 - d;
      const lit = clamp(0.62 - 0.5 * nx + 0.35 * nz + 0.25 * Math.sqrt(best), 0.2, 1.3);
      v = 0.046 * (0.8 + 0.4 * hash(i, j, SEED + 9)) * lit;
      t = hash(i, j, SEED + 10) > 0.9 ? 0.45 : 0.1 + 0.2 * lit;
    }
    return [v, t, best > 0.5];
  }
  function see(x, y) {
    const s = (y - hor) / f;
    const Zg = Math.min(cam.hit(y, 0), ZMAX);
    let za, zb;
    if (h > SLAB[1]) { za = cam.hit(y, SLAB[1]); zb = cam.hit(y, SLAB[0]); }
    else if (h >= SLAB[0]) { za = 0; zb = Math.min(cam.hit(y, SLAB[1]), cam.hit(y, SLAB[0])); }
    else { za = cam.hit(y, SLAB[0]); zb = cam.hit(y, SLAB[1]); }
    // From above, a ray that reaches the crowns before the play plane takes them as it finds them: the wood the
    // sandbox stands in goes on under it.
    const under = h > SLAB[1] && za < D0;
    za = under ? za : Math.max(za, D0); zb = Math.min(zb, Zg, ZMAX);
    const X = (Z) => ((x - cx) * Z) / f;
    if (za < zb) {
      const n = Math.min(10, 2 + Math.ceil(Math.log(zb / za) / Math.log(1.18)));
      for (let k = 0; k < n; k++) {
        const Z = k === 0 ? za : za * (zb / za) ** (k / (n - 1));
        const Xk = X(Z), Zw = Z - D0, dens = under && k === 0 ? Math.max(0.5, density(Xk, Math.max(Zw, 0))) : density(Xk, Zw);
        if (dens < 0.45) continue;
        const Y = cam.Y(y, Z), F = Z / f;
        const top = k === 0 && h > SLAB[1];
        // From the side the stand's outline is ragged: crowns' tops and bottoms vary tree to tree.
        if (!top && (Y > SLAB[1] - 7 + 10 * vnoise(Xk / 9, Zw / 9, SEED + 3) || Y < SLAB[0] - 3 + 6 * vnoise(Xk / 7, Zw / 7, SEED + 4))) continue;
        let v, t = 0.12;
        if (top) {
          // From above: crown domes while they are a few pixels, then their mean and the stand's patchiness.
          const c = crownTop(Xk, Zw, dens), far = smooth(2.5, 9, F);
          const stand = 0.85 + 0.3 * fbm(Xk / 260, Zw / 260, SEED + 7, 3);
          v = mix(c[0], 0.043 * stand * (0.85 + 0.3 * vnoise(Xk / 30, Zw / 30, SEED + 8)), far);
          t = mix(c[1], 0.14, far);
          if (c[2] && far < 0.7 && Z < 6 * D0 && hash(x, y, SEED + 77) < 0.5) tops.push([x, y, Xk, Zw, v]);
        } else {
          // The side of a stand, or the crowns' undersides from beneath.
          const below = Y < SLAB[0] + 1.5 && s < 0;
          v = (below ? 0.018 : 0.034) * (0.75 + 0.5 * (F < 4 ? fbm(Xk / 4, Y / 3, SEED + 9, 3) : vnoise(Xk / 40, Y / 20, SEED + 9)));
        }
        return [...fogged(v * cloud(Xk, Zw), t, x, y, Z, Y), Z];
      }
    }
    if (Zg < ZMAX) {
      const Xg = X(Zg), Zw = Zg - D0, wk = water(Xg, Zw);
      let v, t;
      if (wk === 1 || wk === 2) {
        // Water mirrors the sky at the angle it is seen, a few per cent at grazing incidence the Fresnel way and
        // dimmer looking down, broken by a breeze's ripples.
        v = airOver(hor - s * f) * (0.4 - 0.7 * Math.min(s, 0.4)) * (0.9 + 0.2 * vnoise(Xg / 25, Zw / 6, SEED + 11));
        t = -0.7;
      } else if (wk === 3 || wk === 4) { v = wk === 3 ? 0.16 : 0.09; t = 0.75; }
      else {
        const dens = density(Xg, Zw), farm = Zw > 1500;
        // A forest floor under trees, rough grass in the glades, a patchwork of fields beyond the woods.
        const field = hash(Math.floor(Xg / 310), Math.floor(Zw / 240), SEED + 12);
        const open = farm ? 0.06 + 0.05 * field : 0.05 + 0.02 * vnoise(Xg / 6, Zw / 6, SEED + 13);
        v = mix(open, 0.022 + 0.008 * vnoise(Xg / 3, Zw / 3, SEED + 14), smooth(0.2, 0.6, dens)) * cloud(Xg, Zw);
        t = mix(farm ? 0.3 + 0.35 * field : 0.35, 0.15, dens);
      }
      return [...fogged(v, t, x, y, Zg, 0), Zg];
    }
    return [air(x, y), airTint(y), Infinity];
  }
  for (let r = 0; r < sky.h; r++) for (let k = 0; k < sky.w; k++) {
    const x = k + sky.x0, y = r + sky.y0, [v, t, Z] = see(x, y);
    sky.over(x, y, v, 1, t);
    if (Z === Infinity) continue;
    for (let b = 0; b < BANDS.length; b++) if (Z < BANDS[b] * D0) grounds[b].over(x, y, v, 1, t);
  }

  // The trees one by one, back to front, into bands by distance: band b is nearer than TB[b] play-plane distances.
  const TB = [Infinity, 7, 3, 1.6];
  const trees = TB.map(() => sheet(W, H, colour));
  function drawTree(S, tr, Z, fade) {
    const k = f / Z, x0 = cam.sx(tr.X, Z), rx = tr.crown * k;
    if (x0 + rx + 3 < -MARGIN || x0 - rx - 3 > W + MARGIN) return;
    const yb = cam.sy(0, Z), yt = cam.sy(tr.height, Z), ycb = cam.sy(tr.cb, Z);
    if (yt > H + MARGIN || yb < -MARGIN) return;
    const hw = (tr.dbh / 2) * k, lean = tr.lean * k;
    const y0 = Math.max(Math.ceil(mix(ycb, yt, 0.35)), -MARGIN), y1 = Math.min(Math.floor(yb), H + MARGIN - 1);
    // The stem: split bark, a root flare, the side toward the glade catching its light.
    for (let y = y0; y <= y1; y++) {
      const yn = (y - yt) / (yb - yt), Y = cam.Y(y, Z), T = through(Z, h, Y);
      const centre = x0 + lean * (1 - yn) ** 2, root = smooth(0.9, 1, yn);
      const w = hw * (0.85 + 0.25 * yn + 1.1 * root ** 3), va = air(x0, y) * (1 - T), ta = airTint(y) * (1 - T);
      if (w < 0.5) { S.over(Math.round(centre), y, va + tr.value * T * 1.1, 2 * w * fade, ta + 0.06 * T); continue; }
      for (let x = Math.floor(centre - w); x <= Math.ceil(centre + w); x++) {
        const dx = x + 0.5 - centre, cover = clamp(w + 0.5 - Math.abs(dx), 0, 1);
        if (cover <= 0) continue;
        const streak = bark((dx / Math.max(w, 1)) * 4 + tr.phase + 0.16 * bark(y * 0.17));
        const ridge = bark(dx * 2 + tr.phase + Math.floor((y - yt) / 13) * 0.17);
        const lit = dx < -w + 1.4 * unit && x > W * 0.3;
        const v = tr.value * (0.72 + 0.42 * streak + 0.18 * ridge) + (lit ? 0.02 : 0);
        S.over(x, y, v * T + va, cover * fade, (lit ? 0.65 : 0.06) * T + ta);
      }
    }
    // Dead lower limbs, black against the mist while they are thick enough to see.
    const lw = tr.dbh * 0.12 * k;
    if (lw > 0.35) for (const l of tr.limbs) {
      const len = l.reach * k, steps = Math.ceil(len * 1.5);
      for (let q = 1; q <= steps; q++) {
        const a = q / steps, Yl = l.y + l.rise * a ** 1.4 + 0.15 * Math.sin(a * Math.PI);
        const x = Math.round(x0 + lean * (1 - l.y / tr.height) ** 2 + l.side * (hw + a * len)), y = cam.sy(Yl, Z);
        const th = Math.max(0.5, lw * (1 - 0.8 * a)), T = through(Z, h, Yl), va = air(x, y) * (1 - T);
        for (let yy = Math.floor(y - th); yy <= Math.ceil(y + th - 1); yy++) S.over(x, yy, tr.value * 0.85 * T + va, Math.min(1, th * 2) * fade, 0.06 * T + airTint(yy) * (1 - T));
      }
    }
    // The crown: an ellipsoid of clumps with gaps, lit from the upper left, its edge ragged in metres.
    const ry = ((tr.height - tr.cb) / 2) * k, cy = cam.sy((tr.height + tr.cb) / 2, Z), cxp = x0 + lean * 0.1;
    if (rx < 0.6) {
      const T = through(Z, h, tr.height * 0.8);
      S.over(Math.round(cxp), Math.round(cy), tr.value * 0.8 * tr.tone * T + air(cxp, cy) * (1 - T), Math.min(1, rx * ry * 3) * fade, 0.12 * T + airTint(cy) * (1 - T));
      return;
    }
    const fine = rx > 6, sd = tr.seed, cover = rx < 2 ? clamp(rx * ry, 0.3, 1) : 1;
    for (let y = Math.max(Math.floor(cy - ry * 1.3), -MARGIN); y <= Math.min(Math.ceil(cy + ry * 1.3), H + MARGIN - 1); y++) {
      const ny = (y + 0.5 - cy) / ry, Ym = (cy - y) / k, T = through(Z, h, (tr.height + tr.cb) / 2 + Ym);
      const a = air(cxp, y) * (1 - T), at = airTint(y) * (1 - T);
      for (let x = Math.floor(cxp - rx * 1.3); x <= Math.ceil(cxp + rx * 1.3); x++) {
        const nx = (x + 0.5 - cxp) / rx, d = nx * nx + ny * ny;
        if (d > 1.7) continue;
        const Xm = (x - cxp) / k;
        const n = vnoise(Xm / 1.7, Ym / 1.7, sd) + (fine ? 0.4 * vnoise(Xm / 0.6, Ym / 0.6, sd + 1) - 0.2 : 0);
        if (d > 0.55 + 0.7 * n || (fine && n < 0.32 * (1 - d))) continue;
        const lit = clamp(0.75 - 0.35 * nx - 0.45 * ny + 0.3 * n, 0.3, 1.25);
        S.over(x, y, tr.value * 1.15 * tr.tone * lit * T + a, cover * fade, (tr.warm + 0.15 * lit) * T + at);
      }
    }
  }
  const half = (W / 2 + MARGIN + 4) / f;
  for (let j = Math.ceil((zInd - D0) / TREE.cell); j >= 0; j--) {
    const span = half * (D0 + (j + 1) * TREE.cell) + TREE.crown[1] + 2;
    for (let i = Math.floor(-span / TREE.cell) - 1; i <= Math.ceil(span / TREE.cell); i++) {
      const tr = tree(i, j);
      if (!tr) continue;
      const Z = D0 + tr.Zw, fade = 1 - smooth(0.75 * zInd, zInd, Z);
      if (fade <= 0) continue;
      let b = 0;
      while (b < 3 && Z < TB[b + 1] * D0) b++;
      drawTree(trees[b], tr, Z, fade);
    }
  }

  // The x1 dressing, near things that shrink and go as the camera backs off: light shafts through the roof (only
  // under it), mist bands, the hanging foliage overhead and the undergrowth.
  const roof = 1 - smooth(5, 20, h), near = (6.55 + 2) / (D0 + 2);
  const SHAFTS = [[0.16, 0.025, 0.16], [0.28, 0.045, 0.12], [0.39, 0.018, 0.09]];
  const yh = (y) => (y - hor) / H + 0.5;
  const shafts = roof > 0.05 && paint((x, y) => {
    const yn = yh(y);
    let alpha = 0;
    for (const [start, width, strength] of SHAFTS) {
      const centre = W * (start + 0.36 * yn), hw = W * width * (0.45 + yn);
      alpha += strength * (1 - smooth(hw * 0.7, hw, Math.abs(x - centre)));
    }
    alpha *= roof * smooth(-0.02, 0.12, yn) * (1 - smooth(0.45, 0.9, yn));
    return alpha > 0 ? [0.46, alpha, 0.94] : null;
  });
  const wisps = noise1(rand, 17), mistK = 1 - smooth(0.2, 1.1, u);
  const mist = mistK > 0.05 && paint((x, y) => {
    const yn = yh(y), low = Math.exp(-(((yn - 0.65) / 0.07) ** 2)), high = Math.exp(-(((yn - 0.43) / 0.06) ** 2));
    const opacity = mistK * (0.24 * low + 0.08 * high) * (0.4 + 0.6 * wisps(((x + MARGIN) * 17) / (W + 2 * MARGIN)));
    return [airUnder(x, y) * 1.2 + 0.025, opacity, 0.25];
  });
  const hangK = smooth(0.3, 0.8, near);
  const hanging = hangK > 0.05 && paint((x, y) => {
    const edge = H * (0.035 + 0.15 * grain(x * 0.8 + 37, 13)) * hangK;
    const n = grain(x * 1.7, y * 1.5 + 49), tip = grain(x * 4, y * 2);
    if (y > edge || n + tip * 0.3 < 0.48 + 0.28 * smooth(0, edge, y)) return null;
    return [0.012 + 0.009 * n, 1, 0];
  });
  const shoots = Array.from({ length: Math.ceil(W / 4) }, (_, i) => {
    const x = i * 4 + rand() * 4, y = H * (0.94 + rand() * 0.06), height = H * (0.015 + rand() * 0.06);
    return { x, y, height, lean: (rand() - 0.5) * height };
  });
  const ferns = near > 0.12 && paint((x, y) => {
    const base = H - (H * 0.035 - grain(x * 0.6, 71) * H * 0.025) * near;
    if (y >= base) return [0.012 + 0.008 * grain(x, y), 1, 0.1];
    if (y < H - H * 0.15 * near) return null;
    for (const shoot of shoots) {
      const sy = H - (H - shoot.y) * near, ht = shoot.height * near, a = (sy - y) / ht;
      if (a < 0 || a > 1) continue;
      const dx = x - shoot.x - shoot.lean * near * a;
      const stem = Math.abs(dx) < 0.45 * Math.max(near, 0.6);
      const frond = Math.abs(dx) < ht * 0.32 * (1 - a) && Math.abs(((a * 5) % 1) - Math.abs(dx) / ht) < 0.13;
      if (stem || frond) return [0.018 + 0.012 * (1 - a), 1, 0.1];
    }
    return null;
  });

  const par = (z) => cam.par(z * D0);
  const flow = wind(rand, W, H, { breeze: 3, swirl: 8, gust: 5 });
  const layers = [
    { c: sky.canvas(), par: Math.min(0.3, par(50)) },
    { c: grounds[0].canvas(), par: par(14) },
    { c: trees[0].canvas(), par: par(10) },
    { c: grounds[1].canvas(), par: par(4.5) },
    { c: trees[1].canvas(), par: par(4.6) },
    shafts && { c: shafts, par: 2.3 },
    { c: grounds[2].canvas(), par: par(1.75) },
    { c: trees[2].canvas(), par: par(2.2) },
    leaves(W, H, rand, flow, { n: 140, z0: 0, z1: 0.5, size: 0, cam, cam1 }),
    mist && { c: mist, par: 4.6 },
    { c: trees[3].canvas(), par: par(1.25) },
    hanging && { c: hanging, par: 9.5 },
    ferns && { c: ferns, par: 9 },
    leaves(W, H, rand, flow, { n: 60, z0: 0.5, z1: 1, size: 1, cam, cam1 }),
    tops.length > 50 && above > 0.2 && gusts(W, H, tops, par(2.5)),
  ];
  return layers.filter((l) => l && l.c);
}

// Wind running through the canopy, seen from above: a few hundred lit crown tops of the near land, each brightened as
// a gust's patch passes, the patches carried across at the wind's speed in metres, so in pixels slower the higher the
// camera. The one animated layer from above, where the leaves are sub-pixel and not drawn.
function gusts(W, H, tops, par) {
  const c = document.createElement('canvas'); c.width = W + 2 * MARGIN; c.height = H + 2 * MARGIN;
  const g = c.getContext('2d');
  const pick = [], step = Math.max(1, Math.floor(tops.length / GUST.crowns));
  for (let i = 0; i < tops.length; i += step) pick.push(tops[i]);
  const ink = pick.map(([, , , , v]) => { const [r, gg, b] = colour(Math.min(1, v * 1.9 + 0.02), 0.55); return `rgb(${(r * 255) | 0},${(gg * 255) | 0},${(b * 255) | 0})`; });
  return { c, par, anim(t) {
    g.clearRect(0, 0, c.width, c.height);
    for (let i = 0; i < pick.length; i++) {
      const [x, y, X, Zw] = pick[i], Xt = X - GUST.U * t;
      const a = smooth(0.58, 0.8, 0.7 * vnoise(Xt / GUST.size, Zw / (GUST.size * 1.4), SEED + 21) + 0.3 * vnoise(Xt / 14, Zw / 14, SEED + 22));
      if (a < 0.125) continue;
      g.globalAlpha = Math.round(a * 8) / 8;
      g.fillStyle = ink[i];
      g.fillRect(x + MARGIN, y + MARGIN, 1, 1);
    }
    g.globalAlpha = 1;
  } };
}
