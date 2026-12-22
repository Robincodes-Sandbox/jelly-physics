// The intro reel (public/viewer/intro/): five short clips of the sandbox's materials, recorded at fixed simulation
// ticks off the browser clock (the method of workshop-x.mjs), each tick one frame at 30 fps.
//   JELLY_URL=http://127.0.0.1:<port>/ node tools/promo/intro-reel.mjs [shot ...]   frames to target/intro/<shot>/
//   node tools/promo/intro-reel.mjs --encode                                       the reel, its poster and caption times
// JELLY_URL serves this checkout's public/ with cross-origin isolation headers. Needs the Playwright Chromium on
// Metal, ffmpeg with libx264 and Python with Pillow.
import { createRequire } from 'node:module';
import { mkdirSync, writeFileSync, readdirSync, rmSync, existsSync } from 'node:fs';
import { execFileSync } from 'node:child_process';

// name: [backdrop, width, height, metres a pixel, last tick, caption]
export const SHOTS = {
  pegs: ['observatory', 384, 216, 0.015, 150, 'Sand, snow and three liquids fall through the same rock pegs'],
  kiln: ['cavern', 320, 180, 0.015, 170, 'Lava poured on snow melts it to water and steam'],
  layers: ['hall', 320, 180, 0.015, 170, 'Oil, water, honey and mercury settle by density'],
  jelly: ['aurora', 320, 180, 0.022, 160, 'Two walls of water collapse and toss five jelly blobs'],
  honey: ['ruins', 384, 216, 0.015, 120, 'A ball of honey falls into water and sinks to the floor'],
  swirl: ['observatory', 384, 216, 0.015, 170, 'A water jet stirs two dyed liquids into a pool'],
  wash: ['forest', 320, 180, 0.015, 170, 'A water hose cuts through a bank of sand'],
};
export const ORDER = ['pegs', 'jelly', 'kiln', 'honey', 'swirl'];

const root = new URL('../..', import.meta.url).pathname;
const W = 768, H = 432, FPS = 30;

if (process.argv[2] === '--encode') encode();
else await capture(process.argv.length > 2 ? process.argv.slice(2) : ORDER);

async function capture(names) {
  const { chromium } = createRequire('/Users/robin/Projects/node_modules/')('playwright');
  const base = process.env.JELLY_URL || 'http://127.0.0.1:8863/';
  const browser = await chromium.launch({ channel: 'chromium', args: ['--enable-unsafe-webgpu', '--enable-gpu', '--ignore-gpu-blocklist', '--use-angle=metal'] });
  try {
    for (const name of names) {
      const [sky, width, height, s, end] = SHOTS[name];
      const page = await browser.newPage({ ignoreHTTPSErrors: true, reducedMotion: 'reduce' });
      const path = `${root}target/intro/${name}`;
      rmSync(path, { recursive: true, force: true });
      mkdirSync(path, { recursive: true });
      const url = new URL('?capture', base).href;
      await page.route(url, (r) => r.fulfill({ contentType: 'text/html', body: '<main><div><canvas></canvas></div></main>' }));
      await page.goto(url);
      page.on('pageerror', (e) => console.error(e.message));
      page.on('console', (e) => { if (e.type() === 'error' || e.text().startsWith('take')) console.log(e.text().slice(0, 250)); });
      await page.exposeFunction('save', (t, img) => writeFileSync(`${path}/${t}.png`, Buffer.from(img.split(',')[1], 'base64')));
      console.log(name, await page.evaluate(record, { base, sky, width, height, s, end, name }));
      await page.close();
    }
  } finally { await browser.close(); }
}

// Runs in the page: builds the shot in a bare GPU sandbox, steps it tick by tick and saves each frame.
async function record({ base, sky, width, height, s, end, name }) {
  const gpu = await import(new URL('viewer/gpu/jp_webgpu.js', base)); await gpu.default();
  const c = document.querySelector('canvas'), w = c.width = width + 16, h = c.height = height + 12 + (height % 2);
  let queue;
  const submit = GPUQueue.prototype.submit;
  GPUQueue.prototype.submit = function (...a) { queue = this; return submit.apply(this, a); };
  const v = await gpu.GpuView.create_sandbox(c, w - 8, h - 4, s, s, Math.ceil(w * h * 0.9));
  v.game_world(w, h);
  for (const id of ['slots', 'runner-material', 'hose-power', 'hose-strength', 'hose-reading', 'play-toggle', 'runner-hud', 'joint-hud', 'work-player', 'work-light', 'hp', 'hp-fill', 'work-speed', 'work-power', 'launch', 'joint-close']) {
    const el = document.createElement(id === 'runner-material' ? 'select' : 'div'); el.id = id; document.body.append(el);
  }
  const play = await import(new URL('viewer/workshop.js', base));
  play.install(v, c, w, h, 0, 0, 1);
  const layer = document.querySelector('canvas.workshop');
  const bg = await import(new URL('viewer/backdrop.js', base));
  bg.choose(sky); bg.attach(c, v, w, h, s);
  v.set_lighting(true); v.set_pour_depth(true);
  const ids = Object.fromEntries(JSON.parse(v.materials()).map((m) => [m.name, m.id]));
  const box = (m, l, b, r, t) => v.paint(ids[m], l, b, r, t);
  const slab = (l, b, r, t) => box('rock', l, b, r, t);
  const dot = (m, x, y, r) => {
    for (let j = -r; j <= r; j++) { const u = Math.round(Math.sqrt(r * r - j * j)); box(m, x - u, y + j, x + u + 1, y + j + 1); }
  };
  const f = document.createElement('canvas'); f.width = width; f.height = height;
  const g = f.getContext('2d');
  const mid = w / 2;
  if (name === 'pegs') {
    slab(4, 4, w - 4, 15);
    for (let i = 0; i < 3; i++) for (let x = i % 2 ? 80 : 40; x < w - 24; x += 80) dot('rock', x, 43 + i * 41, 10);
    ['water', 'sand', 'orange juice', 'snow', 'purple sea'].forEach((m, i) => dot(m, 40 + i * 80, 185, 32));
  }
  if (name === 'kiln') {
    slab(4, 4, w - 4, 16); box('snow', 4, 16, w - 4, 56);
    slab(4, 56, 90, 102); slab(w - 90, 56, w - 4, 102);
    box('lava', 4, 102, 88, 137); box('lava', w - 88, 102, w - 4, 137);
  }
  if (name === 'layers') {
    slab(4, 4, w - 4, 14); slab(4, 14, 40, 120); slab(w - 40, 14, w - 4, 120);
    [['mercury', 0.2], ['honey', 0.4], ['water', 0.6], ['oil', 0.8]].forEach(([m, k], i) => dot(m, Math.round(40 + k * (w - 80)), 110 + (i % 2) * 28, 21));
  }
  if (name === 'jelly') {
    slab(4, 4, w - 4, 12); box('water', 4, 12, w - 4, 44);
    box('water', 4, 44, 66, 108); box('water', w - 66, 44, w - 4, 108);
    for (let i = 0; i < 5; i++) v.spawn_blob_shape(76 + 46 * i, 109 + 26 * Math.sin(i * 4), 2, 1, 0);
  }
  if (name === 'honey') {
    slab(4, 4, w - 4, 18); box('water', 4, 18, w - 4, 50);
    box('water', 4, 50, 88, 208); box('water', w - 88, 50, w - 4, 208);
    dot('honey', mid, 161, 41);
  }
  if (name === 'swirl') {
    slab(4, 4, w - 4, 16); box('water', 4, 16, w - 4, 58);
    dot('purple sea', 103, 153, 65); dot('orange juice', w - 103, 153, 65);
  }
  if (name === 'wash') {
    slab(4, 4, w - 4, 14); slab(4, 14, 120, 70);
    box('sand', 4, 70, 120, 130); box('sand', 120, 14, 200, 60);
  }
  let peak = 0;
  for (let t = 0; t <= end; t++) {
    let input = [0, 0, false, false, 0, 0, 0, 0];
    const pour = (m, x, y, width, angle, pressure) => { input = [x, y, true, false, width, ids[m], angle, pressure]; };
    if (name === 'kiln') pour('lava', mid, 4, 29, 0.35 * Math.sin(t * 0.045), 16000);
    if (name === 'swirl') pour('water', mid, 12, 18, 0.72 * Math.sin(t * 0.044), 30000);
    if (name === 'wash' && t > 10) pour('water', w - 30, 8, 14, 1.1 + 0.15 * Math.sin(t * 0.05), 30000);
    v.sense(); v.step(...input);
    const start = performance.now(); await queue.onSubmittedWorkDone();
    peak = Math.max(peak, v.particles());
    if (v.failed() || v.substeps() >= v.substep_cap() || !(Math.max(v.vmax(), v.body_speed()) < 35) || performance.now() - start > 1600) throw Error('unsafe tick ' + t);
    v.present(); bg.refract(v, 0, 0, w, h); play.draw();
    g.save(); g.translate(-8, height + 8 - h); bg.under(g, w, h); g.drawImage(c, 0, 0); g.drawImage(layer, 0, 0); g.restore();
    await window.save(t, f.toDataURL());
  }
  return peak;
}

// The reel: each shot scaled to 768x432 by nearest neighbour (the 384-wide shots by exactly 2), cut together as one
// H.264 MP4 with a poster; intro.json holds each caption's start in seconds. At this size H.264 at CRF 32 kept more
// detail than VP9 for less (1.6 MB against 1.9 MB for a softer picture), and plays everywhere, so there is no WebM.
function encode() {
  const out = `${root}public/viewer/intro/`;
  mkdirSync(out, { recursive: true });
  const dir = `${root}target/intro/`;
  const list = [];
  const cues = [];
  let at = 0;
  for (const name of ORDER) {
    const frames = readdirSync(dir + name).filter((f) => f.endsWith('.png')).map((f) => +f.slice(0, -4)).sort((a, b) => a - b);
    const first = frames[Math.min(10, frames.length - 1)];
    const used = frames.filter((t) => t >= first);
    cues.push({ at: +at.toFixed(3), text: SHOTS[name][5], shot: name });
    for (const t of used) list.push(`file '${dir}${name}/${t}.png'\nduration ${(1 / FPS).toFixed(5)}`);
    at += used.length / FPS;
  }
  list.push(list.at(-1).split('\n')[0]);
  writeFileSync(dir + 'list.txt', list.join('\n') + '\n');
  const vf = `scale=${W}:${H}:flags=neighbor,setsar=1,format=yuv420p`;
  const ff = (args) => execFileSync('/opt/homebrew/bin/ffmpeg', ['-y', '-loglevel', 'error', '-f', 'concat', '-safe', '0', '-i', dir + 'list.txt', ...args], { stdio: 'inherit' });
  ff(['-vf', vf, '-r', String(FPS), '-c:v', 'libx264', '-preset', 'slow', '-crf', '32', '-profile:v', 'high', '-pix_fmt', 'yuv420p', '-movflags', '+faststart', '-an', out + 'reel.mp4']);
  const posterShot = ORDER[0];
  const pf = readdirSync(dir + posterShot).filter((f) => f.endsWith('.png')).map((f) => +f.slice(0, -4)).sort((a, b) => a - b);
  // This ffmpeg has no WebP encoder; Pillow writes the poster.
  execFileSync('python3', ['-c', 'import sys; from PIL import Image; Image.open(sys.argv[1]).convert("RGB").resize((int(sys.argv[3]), int(sys.argv[4])), Image.NEAREST).save(sys.argv[2], quality=80, method=6)',
    `${dir}${posterShot}/${pf[Math.floor(pf.length * 0.45)]}.png`, out + 'poster.webp', String(W), String(H)]);
  writeFileSync(out + 'intro.json', JSON.stringify({ duration: +at.toFixed(3), cues }, null, 1) + '\n');
  for (const f of ['reel.mp4', 'poster.webp']) if (existsSync(out + f)) console.log(f, execFileSync('du', ['-h', out + f]).toString().split('\t')[0]);
}
