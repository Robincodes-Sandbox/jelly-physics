// Distant scenery behind the sandbox. The base, silhouettes and foreground each keep their own parallax.
import { MARGIN, bayer, hash, mulberry, noise1 } from './kit.js';

const THEMES = {
  dunes:      { sky: [[31, 23, 35], [123, 77, 59], [51, 29, 34]], far: '#74504d', mid: '#543c41', near: '#332930', seed: 13 },
  aurora:     { sky: [[10, 16, 33], [31, 65, 65], [20, 35, 49]], far: '#344c5a', mid: '#233544', near: '#182736', seed: 37 },
  city:       { sky: [[20, 20, 43], [77, 51, 92], [38, 31, 55]], far: '#544667', mid: '#362f50', near: '#23253d', seed: 76 },
  coast:      { sky: [[22, 33, 51], [85, 107, 117], [36, 61, 75]], far: '#4d6670', mid: '#314953', near: '#223440', seed: 92 },
  ruins:      { sky: [[18, 36, 37], [76, 105, 87], [32, 55, 51]], far: '#506a5a', mid: '#354e45', near: '#213731', seed: 56 },
  cavern:     { sky: [[14, 18, 30], [33, 47, 79], [16, 24, 46]], far: '#344268', mid: '#242d4e', near: '#171f36', seed: 112 },
  observatory:{ sky: [[11, 13, 29], [45, 38, 77], [25, 28, 52]], far: '#414468', mid: '#313554', near: '#212844', seed: 101 },
};

function sky(w, h, palette, seed) {
  const canvas = document.createElement('canvas');
  canvas.width = w;
  canvas.height = h;
  const g = canvas.getContext('2d');
  const pixels = g.createImageData(w, h);
  for (let y = 0; y < h; y++) {
    const p = y / h * 2;
    const a = palette[p < 1 ? 0 : 1], b = palette[p < 1 ? 1 : 2];
    const f = p % 1;
    for (let x = 0; x < w; x++) {
      const i = 4 * (y * w + x), d = 4 * bayer(x, y) + 2 * hash(x >> 2, y, seed);
      for (let k = 0; k < 3; k++) pixels.data[i + k] = a[k] + (b[k] - a[k]) * f + d;
      pixels.data[i + 3] = 255;
    }
  }
  g.putImageData(pixels, 0, 0);
  return canvas;
}

function layer(w, h, par, draw) {
  const c = document.createElement('canvas');
  c.width = w;
  c.height = h;
  draw(c.getContext('2d'));
  return { c, par };
}

function disc(g, x, y, radius, colour) {
  g.fillStyle = colour;
  for (let dy = -radius; dy <= radius; dy++) {
    const dx = Math.floor(Math.sqrt(radius * radius - dy * dy));
    g.fillRect(Math.round(x) - dx, Math.round(y) + dy, 2 * dx + 1, 1);
  }
}

function ridge(g, w, h, seed, colour, altitude, amplitude, wavelength, jagged = 0) {
  const shape = noise1(mulberry(seed), 48);
  g.fillStyle = colour;
  for (let x = 0; x < w; x++) {
    const peak = shape(x / wavelength);
    const y = Math.floor(h * (altitude - amplitude * peak) + jagged * hash(x, 0, seed));
    g.fillRect(x, y, 1, h - y);
  }
}

function stars(g, w, h, r, colour, count) {
  g.fillStyle = colour;
  for (let i = 0; i < count; i++) {
    const x = Math.floor(r() * w), y = Math.floor(r() * h * 0.52);
    g.fillRect(x, y, i % 13 === 0 ? 2 : 1, 1);
    if (i % 17 === 0) g.fillRect(x, y - 1, 1, 3);
  }
}

function dunes(g, w, h, t, z, foreground) {
  if (!foreground) {
    disc(g, w * 0.7, h * 0.33, Math.round(h * 0.099), '#b47d5e');
    ridge(g, w, h, t.seed, t.far, 0.64, 0.25, w * 0.10 / z);
    ridge(g, w, h, t.seed + 5, t.mid, 0.86, 0.23, w * 0.14 / z);
    return;
  }
  const r = mulberry(t.seed);
  ridge(g, w, h, t.seed + 9, t.near, 1.07, 0.33, w * 0.23 / z);
  for (let i = 0; i < 75; i++) {
    const x = r() * w, y = (0.88 + r() * 0.12) * h;
    g.fillStyle = '#70514d66';
    g.fillRect(x | 0, y | 0, 1 + (r() * 9 | 0), 1);
  }
}

function aurora(g, w, h, t, z, foreground) {
  if (!foreground) {
    stars(g, w, h, mulberry(t.seed), '#85a8ad', 72);
    for (let x = 0; x < w; x++) {
      const y = h * (0.31 - 0.08 * Math.sin(8 * x / w) + 0.027 * Math.sin(22 * x / w));
      const a = hash(x, 1, t.seed), length = h * (0.04 + 0.13 * a);
      g.fillStyle = '#5a997516';
      g.fillRect(x, y - length, 1, length);
      g.fillStyle = '#59978564';
      g.fillRect(x, y, 1, 1 + (3 * a | 0));
    }
    ridge(g, w, h, t.seed, t.far, 0.72, 0.22, w * 0.09 / z, 3);
  } else {
    ridge(g, w, h, t.seed + 9, t.near, 0.92, 0.13, w * 0.15 / z, 2);
  }
}

function city(g, w, h, t, z, foreground) {
  const r = mulberry(t.seed + Number(foreground));
  const step = Math.max(7, Math.round(w * 0.063 / z));
  const floor = Math.round(h * (foreground ? 0.86 : 0.69));
  for (let x = -step; x < w; x += step) {
    const bw = Math.floor(step * (0.48 + r() * 0.38));
    const y = floor - Math.floor(h * (0.07 + r() * (foreground ? 0.37 : 0.20)));
    g.fillStyle = foreground ? t.near : t.far;
    g.fillRect(x, y, bw, h - y);
    if (r() > 0.45) g.fillRect(x + (bw >> 1), y - 8, 1, 8);
    for (let yy = y + 5; yy < floor; yy += 5) {
      for (let xx = x + 3; xx < x + bw - 2; xx += 4) {
        if (r() > 0.46) {
          g.fillStyle = r() > 0.88 ? '#a57072' : foreground ? '#64526e' : '#80617a';
          g.fillRect(xx, yy, 2, 1);
        }
      }
    }
  }
}

function coast(g, w, h, t, z, foreground) {
  const r = mulberry(t.seed);
  if (!foreground) {
    const y = Math.round(h * 0.56);
    g.fillStyle = t.mid;
    g.fillRect(0, y, w, h - y);
    for (let i = 0; i < 175; i++) {
      const depth = r(), x = Math.floor(r() * w);
      g.fillStyle = i % 9 === 0 ? '#9eb1af' : '#5f7c84';
      g.fillRect(x, y + Math.floor(depth * (h - y)), Math.floor(2 + depth * r() * w * 0.10), 1);
    }
    return;
  }
  const x = Math.round(w * 0.79), base = Math.round(h * 0.73);
  for (let i = 0; i < 31; i++) {
    const a = x + Math.floor((i - 5) * w * 0.012 / z);
    const top = base + Math.abs(i - 7) * 2 + Math.floor(r() * h * 0.14);
    g.fillStyle = i % 3 === 0 ? t.mid : t.near;
    g.fillRect(a, top, Math.ceil(w * 0.015 / z), h - top);
  }
  g.fillStyle = '#3a4c54';
  const tower = Math.max(6, Math.floor(h * 0.045));
  g.fillRect(x, base - Math.floor(h * 0.17), tower, Math.floor(h * 0.24));
  g.fillStyle = '#c0a882';
  g.fillRect(x - 1, base - Math.floor(h * 0.17), tower + 2, 3);
}

function ruins(g, w, h, t, z, foreground) {
  if (!foreground) {
    ridge(g, w, h, t.seed, t.far, 0.76, 0.29, w * 0.10 / z);
    return;
  }
  const span = Math.max(16, Math.round(w * 0.172 / z)), y = Math.floor(h * 0.57);
  const x0 = -Math.floor(span * 0.38), spring = Math.floor(h * 0.16);
  for (let x = 0; x < w; x++) {
    const a = ((x - x0) % span + span) % span / span * 2 - 1;
    const arch = Math.sqrt(Math.max(0, 1 - (a / 0.83) ** 2));
    const solid = Math.abs(a) > 0.83;
    g.fillStyle = t.near;
    g.fillRect(x, y - spring - 8, 1, solid ? h - y + spring + 8 : spring + 8 - Math.floor(spring * arch));
    g.fillStyle = '#607862';
    g.fillRect(x, y - spring - 8, 1, 2);
  }
  const water = Math.round(h * 0.83), r = mulberry(t.seed + 8);
  g.fillStyle = '#2b423a';
  g.fillRect(0, water, w, h - water);
  for (let i = 0; i < 48; i++) {
    g.fillStyle = i % 7 ? '#465e50' : '#668071';
    g.fillRect((w * r()) | 0, water + ((h - water) * r() | 0), 3 + (r() * w * 0.04 | 0), 1);
  }
}

function cavern(g, w, h, t, z, foreground) {
  const r = mulberry(t.seed + Number(foreground));
  if (!foreground) {
    ridge(g, w, h, t.seed, t.far, 0.87, 0.36, w * 0.12 / z, 3);
    for (let i = 0; i < 25; i++) {
      const x = Math.round(w * r()), y = Math.round(h * (0.64 + 0.26 * r()));
      const size = Math.floor(3 + h * 0.10 * r());
      for (let k = 0; k < size; k++) {
        const cx = x + Math.floor(k / 4);
        g.fillStyle = k < 2 ? '#91a0c9' : '#596faa';
        g.fillRect(cx, y + k, Math.ceil(0.22 * k) + 1, 1);
      }
    }
  } else {
    const rock = noise1(r, 16);
    g.fillStyle = t.near;
    for (let x = 0; x < w; x++) {
      const depth = Math.floor(h * (0.045 + 0.33 * rock(x / (w * 0.15 / z)) ** 3));
      g.fillRect(x, 0, 1, depth);
    }
  }
}

function observatory(g, w, h, t, z, foreground) {
  if (!foreground) {
    stars(g, w, h, mulberry(t.seed), '#777596', 115);
    disc(g, w * 0.28, h * 0.31, Math.floor(h * 0.073), '#9196b2');
    ridge(g, w, h, t.seed, t.far, 0.75, 0.16, w * 0.12 / z, 1);
  } else {
    ridge(g, w, h, t.seed + 1, t.near, 1.02, 0.23, w * 0.16 / z);
    const x = Math.round(w * 0.70), y = Math.round(h * 0.71), r = Math.floor(h * 0.115);
    g.fillStyle = t.near;
    g.fillRect(x - r, y, 2 * r + 1, h - y);
    g.save();
    g.beginPath();
    g.rect(x - r, y - r, 2 * r + 1, r);
    g.clip();
    disc(g, x, y, r, '#515574');
    g.restore();
    g.fillStyle = '#282d49';
    g.fillRect(x - r, y, 2 * r + 1, 3);
    g.fillRect(x + Math.floor(r * 0.15), y - r + 2, 3, r - 1);
    g.fillStyle = '#ab9b80';
    g.fillRect(x - 2, y + Math.floor(h * 0.21), 4, 5);
  }
}

const art = { dunes, aurora, city, coast, ruins, cavern, observatory };
export const LANDSCAPES = Object.fromEntries(Object.keys(art).map(name => [name, {
  build(W, H, metres) {
    const w = W + 2 * MARGIN, h = H + 2 * MARGIN;
    const theme = THEMES[name];
    const zoom = 1 + Math.log10(Math.max(1, metres / 0.015)) * 0.25;
    return [
      { c: sky(w, h, theme.sky, theme.seed), par: 0 },
      layer(w, h, 3, g => art[name](g, w, h, theme, zoom, false)),
      layer(w, h, 8, g => art[name](g, w, h, theme, zoom, true)),
    ];
  }
}]));
