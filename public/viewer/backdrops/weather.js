// The mountain's weather (#177). All numbers are presentation choices in play pixels
// and seconds; the wind is kit's evolving curl field, not independent sine-wave flakes.
import { MARGIN, bayer, clamp, smooth, tile } from './kit.js';

const TW = 512, TH = 128, SCALE = 2, ROW_PHASES = 4, LEVEL = 2.2 / 255;
const lookup = (a, x, y) => a[((y | 0) & (TH - 1)) * TW + ((x | 0) & (TW - 1))];

export function churn(W, H, rand, { colour, base }) {
  const c = document.createElement('canvas');
  c.width = Math.ceil((W + 2 * MARGIN) / SCALE);
  c.height = Math.ceil((H * 0.64 + MARGIN) / SCALE);
  const g = c.getContext('2d'), img = g.createImageData(c.width, c.height), pixels = new Uint32Array(img.data.buffer);
  const cloud = tile(rand, TW, TH, 10, 5, 0.55), a = tile(rand, TW, TH, 3, 3), b = tile(rand, TW, TH, 3, 3);
  const colours = new Uint32Array(128 * 4);
  for (let v = 0; v < 128; v++) for (let tint = 0; tint < 4; tint++) {
    const rgb = colour(v * LEVEL, tint / 3).map((x) => Math.round(clamp(x, 0, 1) * 255));
    colours[v * 4 + tint] = (255 << 24) | (rgb[2] << 16) | (rgb[1] << 8) | rgb[0];
  }
  let phase = 0;
  return { c, par: 0.4, s: SCALE, anim(t, dt) {
    for (let j = 0; j < c.height; j++) {
      if (dt && (j & (ROW_PHASES - 1)) !== phase) continue;
      const yn = (j * SCALE - MARGIN) / H;
      const cover = 1 - 0.45 * smooth(0.15, 0.62, yn), background = base(j * SCALE - MARGIN);
      for (let i = 0; i < c.width; i++) {
        const wa = lookup(a, i + 1.9 * t, j) - 0.5, wb = lookup(b, i - 1.3 * t, j + 0.45 * t) - 0.5;
        const u = i + 0.7 * t + 90 * wa, v = j + 40 * wb;
        const d = 0.62 * lookup(cloud, u, v) + 0.38 * lookup(cloud, 2 * u - 2.1 * t, 2 * v + 30 * wa);
        const k = smooth(0, 1, (d - 0.5 + 0.2 * cover) / 0.26);
        const value = background * (1 - 0.34 * k) + 0.07 * k * (1 - k) + 0.04 * (1 - k) * (1 - cover);
        const level = clamp(Math.round(value / LEVEL + bayer(i, j)), 0, 127);
        pixels[j * c.width + i] = colours[level * 4 + clamp((3 * (1 - k)) | 0, 0, 3)];
      }
    }
    g.putImageData(img, 0, 0);
    phase = (phase + 1) & (ROW_PHASES - 1);
  } };
}

export function snow(W, H, rand, air, { n, z0, z1, colour }) {
  const c = document.createElement('canvas'); c.width = W; c.height = H;
  const g = c.getContext('2d'), velocity = [0, 0];
  const flakes = Array.from({ length: n }, (_, i) => {
    const z = z0 + (z1 - z0) * ((i + rand()) / n) ** 1.6;
    return { x: rand() * W, y: rand() * H, z, fall: (5 + 30 * z ** 1.5) * (0.8 + 0.4 * rand()), ph: rand() * Math.PI * 2, w: 0.8 + rand() };
  });
  const inks = Array.from({ length: 4 }, (_, k) => {
    const rgb = colour(0.48 + 0.055 * k, 0.6).map((x) => Math.round(255 * x));
    return `rgba(${rgb.join(',')},${0.25 + 0.17 * k})`;
  });
  return { c, par: 0, x: 0, y: 0, anim(t, dt, pos) {
    g.clearRect(0, 0, W, H);
    for (let bucket = 0; bucket < 4; bucket++) {
      g.fillStyle = inks[bucket];
      for (const f of flakes) {
        if (Math.min(3, (f.z * 4) | 0) !== bucket) continue;
        air.at(f.x, f.y + 700 * f.z, t, velocity);
        f.x = (f.x + (velocity[0] * (0.3 + 1.1 * f.z) + 3 * Math.sin(t * f.w + f.ph)) * dt + W) % W;
        f.y = (f.y + (f.fall + velocity[1] * 0.2) * dt + H) % H;
        const par = 1.5 + 9 * f.z;
        const x = Math.round((f.x - pos.x * par + W) % W), y = Math.round((f.y - pos.y * par * 0.6 + H) % H);
        const size = f.z > 0.76 ? 2 : 1;
        g.fillRect(x, y, size, size);
        if (f.z > 0.9) { g.globalAlpha = 0.22; g.fillRect(x - 1, y, 4, 1); g.fillRect(x, y - 1, 1, 4); g.globalAlpha = 1; }
      }
    }
  } };
}
