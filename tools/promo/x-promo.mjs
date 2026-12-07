// X / Twitter promo video for Jelly Physics: 4 clever, self-explaining physics scenes
// (letters made of real materials, thermal MELT/BURN chain reaction, buoyancy & rigid dominos,
// and a PHYSICS rigid-body dam smash), recorded at 1280x720 high-quality WebGPU and assembled at 30 fps.
//
// Usage: node tools/promo/x-promo.mjs [out.mp4]

import { chromium } from '/Users/robin/Projects/node_modules/playwright/index.mjs';
import { writeFileSync, mkdirSync, rmSync } from 'node:fs';
import { execFileSync } from 'node:child_process';
import path from 'node:path';

const W = 1280, H = 720, FPS = 30;
const URL = process.env.JELLY_URL ?? 'https://pixel-game-4-upload.projects.localhost/';
const OUT = path.resolve(process.argv[2] ?? path.join(new globalThis.URL('.', import.meta.url).pathname, 'jelly-physics-x-promo.mp4'));
const WORK = path.join(new globalThis.URL('.', import.meta.url).pathname, '.x-promo-work');

// Crisp 5x7 pixel-art uppercase font (each row is 5 chars, '#' = filled)
const FONT57 = {
  A: ['.###.', '#...#', '#...#', '#####', '#...#', '#...#', '#...#'],
  B: ['####.', '#...#', '#...#', '####.', '#...#', '#...#', '####.'],
  C: ['.####', '#....', '#....', '#....', '#....', '#....', '.####'],
  D: ['####.', '#...#', '#...#', '#...#', '#...#', '#...#', '####.'],
  E: ['#####', '#....', '#....', '####.', '#....', '#....', '#####'],
  F: ['#####', '#....', '#....', '####.', '#....', '#....', '#....'],
  G: ['.####', '#....', '#....', '#..##', '#...#', '#...#', '.####'],
  H: ['#...#', '#...#', '#...#', '#####', '#...#', '#...#', '#...#'],
  I: ['#####', '..#..', '..#..', '..#..', '..#..', '..#..', '#####'],
  J: ['..###', '...#.', '...#.', '...#.', '#..#.', '#..#.', '.##..'],
  K: ['#...#', '#..#.', '#.#..', '##...', '#.#..', '#..#.', '#...#'],
  L: ['#....', '#....', '#....', '#....', '#....', '#....', '#####'],
  M: ['#...#', '##.##', '#.#.#', '#...#', '#...#', '#...#', '#...#'],
  N: ['#...#', '##..#', '#.#.#', '#..##', '#...#', '#...#', '#...#'],
  O: ['.###.', '#...#', '#...#', '#...#', '#...#', '#...#', '.###.'],
  P: ['####.', '#...#', '#...#', '####.', '#....', '#....', '#....'],
  R: ['####.', '#...#', '#...#', '####.', '#.#..', '#..#.', '#...#'],
  S: ['.####', '#....', '#....', '.###.', '....#', '....#', '####.'],
  T: ['#####', '..#..', '..#..', '..#..', '..#..', '..#..', '..#..'],
  U: ['#...#', '#...#', '#...#', '#...#', '#...#', '#...#', '.###.'],
  V: ['#...#', '#...#', '#...#', '#...#', '.#.#.', '.#.#.', '..#..'],
  W: ['#...#', '#...#', '#...#', '#...#', '#.#.#', '##.##', '#...#'],
  X: ['#...#', '#...#', '.#.#.', '..#..', '.#.#.', '#...#', '#...#'],
  Y: ['#...#', '#...#', '.#.#.', '..#..', '..#..', '..#..', '..#..'],
  Z: ['#####', '....#', '...#.', '..#..', '.#...', '#....', '#####'],
  ' ': ['.....', '.....', '.....', '.....', '.....', '.....', '.....'],
};

const HIDE_UI_CSS = `
body > canvas, body > span, header, #tools, #intro-card, #pause-sign, #mob-bar, #mob-tour, #mob-tune,
#info, #branch-notes, #note, #ask, .pane .label, .pane canvas.over, #app-credit, #app-loading {
  display: none !important;
}
body { margin: 0 !important; overflow: hidden !important; background: #0d0f14 !important; }
`;

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

async function openViewer() {
  const browser = await chromium.launch({
    channel: 'chromium',
    headless: true,
    args: ['--ignore-certificate-errors', '--enable-unsafe-webgpu', '--enable-gpu', '--ignore-gpu-blocklist', '--use-angle=metal'],
  });
  const ctx = await browser.newContext({ viewport: { width: W, height: H }, ignoreHTTPSErrors: true, deviceScaleFactor: 1 });
  const page = await ctx.newPage();
  page.on('pageerror', (e) => console.log('PAGEERROR:', e.message));
  await page.addInitScript(() => {
    try { localStorage.setItem('jp.intro.hide', '1'); } catch {}
  });
  await page.goto(URL);
  await page.waitForFunction(() => !document.getElementById('status')?.textContent.startsWith('loading') && globalThis.jpDebug?.view?.(), null, { timeout: 30000 });
  await page.addStyleTag({ content: HIDE_UI_CSS });

  // Switch to high quality (density = 2) for rich, fine-grained 1.88 cm promo visuals.
  await page.evaluate(() => {
    const opt = document.querySelector('#res [data-value="2"]');
    if (opt && !opt.classList.contains('on')) {
      opt.click();
      setTimeout(() => document.getElementById('ask-yes')?.click(), 30);
    }
  });
  await page.waitForFunction(() => {
    const lbl = document.getElementById('label')?.textContent ?? '';
    return lbl.includes('1.88 cm') && globalThis.jpDebug?.view?.();
  }, null, { timeout: 20000 });
  await sleep(300);

  // Install clean helper functions inside the page for stamping shapes, letters, boxes, backdrop, and pause.
  await page.evaluate((font) => {
    globalThis.__FONT = font;
    globalThis.__promo = {
      dims() {
        const { jp, h } = jpDebug.cpu();
        return { x0: jp.jp_view_x0(h), y0: jp.jp_view_y0(h), w: jp.jp_width(h), h: jp.jp_height(h) };
      },
      matId(name) {
        const { jp, h } = jpDebug.cpu();
        const n = jp.jp_material_count(h);
        const dec = new TextDecoder();
        for (let id = 1; id <= n; id++) {
          const ptr = jp.jp_material_name(h, id);
          const s = dec.decode(new Uint8Array(jp.memory.buffer, ptr, jp.jp_name_len()).slice());
          if (s === name) return id;
        }
        throw new Error(`unknown material: ${name}`);
      },
      setBackdrop(name) {
        const btn = [...document.querySelectorAll('#bkd-btns button')].find((b) => b.textContent.trim().toLowerCase() === name);
        btn?.click();
      },
      setPaused(want) {
        if (jpDebug.pad().paused !== want) document.getElementById('pause').click();
      },
      restart() {
        document.getElementById('restart').click();
      },
      stepOne() {
        jpDebug.view()?.frame(1, 0, 0, false, false, 8, 1, 0, 0);
      },
      present() {
        jpDebug.view()?.present();
      },
      simTime() {
        return jpDebug.view()?.seconds?.() ?? 0;
      },
      particles() {
        return jpDebug.view()?.particles?.() ?? 0;
      },
      // Stamp a filled rectangle in fractional world coords [fx0..fx1, fy0..fy1] where fy=0 is floor, fy=1 is top.
      rect(mat, fx0, fy0, fx1, fy1, { hang = false, compact = 0.5, temp = NaN } = {}) {
        const d = this.dims();
        const view = jpDebug.view();
        const id = this.matId(mat);
        const ix0 = Math.round(d.x0 + 8 + fx0 * (d.w - 16));
        const iy0 = Math.round(d.y0 + 8 + fy0 * (d.h - 16));
        const ix1 = Math.round(d.x0 + 8 + fx1 * (d.w - 16));
        const iy1 = Math.round(d.y0 + 8 + fy1 * (d.h - 16));
        const rw = Math.max(2, ix1 - ix0), rh = Math.max(2, iy1 - iy0);
        const mask = new Uint8Array(rw * rh).fill(1);
        return JSON.parse(view.shape(id, ix0, iy0, rw, rh, mask, compact, compact, temp, temp, hang));
      },
      // Stamp one bold pixel-art letter at fractional center (fcx, fcy), scale = world pixels per font cell.
      letter(ch, mat, fcx, fcy, scale, { hang = false, compact = 0.5, temp = NaN } = {}) {
        const rows = globalThis.__FONT[ch.toUpperCase()];
        if (!rows) return null;
        const d = this.dims();
        const view = jpDebug.view();
        const id = this.matId(mat);
        const rw = 5 * scale, rh = 7 * scale;
        const mask = new Uint8Array(rw * rh);
        // rows[0] is top of letter; view.shape expects row 0 at bottom (y up)
        for (let r = 0; r < 7; r++) {
          for (let c = 0; c < 5; c++) {
            if (rows[r][c] !== '#') continue;
            const by = (6 - r) * scale;
            const bx = c * scale;
            for (let dy = 0; dy < scale; dy++) {
              for (let dx = 0; dx < scale; dx++) {
                mask[(by + dy) * rw + (bx + dx)] = 1;
              }
            }
          }
        }
        const ix0 = Math.round(d.x0 + 8 + fcx * (d.w - 16) - rw / 2);
        const iy0 = Math.round(d.y0 + 8 + fcy * (d.h - 16) - rh / 2);
        return JSON.parse(view.shape(id, ix0, iy0, rw, rh, mask, compact, compact, temp, temp, hang));
      },
      // Stamp a whole word centered at (fcx, fcy), with either one material or an array per letter.
      word(text, mats, fcx, fcy, scale, opts = {}) {
        const d = this.dims();
        const innerW = d.w - 16;
        const stepPx = 6 * scale;
        const totalPx = text.length * stepPx - scale;
        const startX = fcx - (totalPx / 2) / innerW;
        const out = [];
        for (let i = 0; i < text.length; i++) {
          const ch = text[i];
          if (ch === ' ') continue;
          const m = Array.isArray(mats) ? mats[i % mats.length] : mats;
          const lx = startX + ((i * stepPx + 2.5 * scale) / innerW);
          out.push(this.letter(ch, m, lx, fcy, scale, opts));
        }
        return out;
      },
      // Select hose material + brush size + aim angle (deg from down, +right/-left) + strength steps.
      hoseSetup(mat, brushVal, aimSteps = 0, powerSteps = 0) {
        const btn = [...document.querySelectorAll('#palette button')].find((b) => b.textContent === mat);
        if (btn) btn.click();
        const s = document.getElementById('brush');
        s.value = String(brushVal);
        s.dispatchEvent(new Event('change'));
        // Reset aim/power isn't exposed directly; we use keyboard from current state in Node wrapper.
      },
    };
  }, FONT57);

  return { browser, page };
}

// Helper to record one self-contained scene clip to an MP4 at 30 fps.
async function recordClip(page, name, holdSec, simSec, setupFn, actionFn) {
  console.log(`\n=== Recording scene: ${name} ===`);
  // Restart sandbox cleanly and pause immediately
  await page.evaluate(() => { __promo.restart(); });
  await page.waitForFunction(() => globalThis.jpDebug?.view?.() && __promo.particles() === 0, null, { timeout: 10000 });
  await page.evaluate(() => { __promo.setPaused(true); });
  await sleep(120);

  // Build the scene while paused, then advance 1 tick so queued particles & rigid bodies render crisply in hold.jpg.
  await setupFn();
  await page.evaluate(() => { __promo.stepOne(); __promo.present(); });
  await sleep(200);

  const clipDir = path.join(WORK, name);
  rmSync(clipDir, { recursive: true, force: true });
  mkdirSync(clipDir, { recursive: true });

  // Capture crisp opening frozen tableau JPEG for `holdSec` (same codec as screencast frames!)
  const holdJpg = path.join(clipDir, 'hold.jpg');
  await page.screenshot({ path: holdJpg, type: 'jpeg', quality: 92 });

  // Start CDP screencast for live simulation phase
  const frames = [];
  const samples = [];
  const cdp = await page.context().newCDPSession(page);
  cdp.on('Page.screencastFrame', ({ data, metadata, sessionId }) => {
    frames.push({ t: metadata.timestamp, data });
    cdp.send('Page.screencastFrameAck', { sessionId }).catch(() => {});
  });
  await cdp.send('Page.startScreencast', { format: 'jpeg', quality: 92, maxWidth: W, maxHeight: H, everyNthFrame: 1 });

  // Auto-resume if runaway guard ever triggers during extreme splashes
  const guardTimer = setInterval(async () => {
    const st = await page.evaluate(() => document.getElementById('status')?.textContent ?? '').catch(() => '');
    if (st.includes('paused:')) {
      console.log('  [guard resumed]', st.slice(0, 80));
      await page.evaluate(() => document.getElementById('pause')?.click()).catch(() => {});
    }
  }, 40);
  const sampler = setInterval(async () => {
    const w = Date.now() / 1000;
    const s = await page.evaluate(() => __promo.simTime()).catch(() => null);
    if (s != null) samples.push([w, s]);
  }, 20);

  // Unpause & run choreography!
  const tStart = await page.evaluate(() => __promo.simTime());
  await page.evaluate(() => { __promo.setPaused(false); });
  const waitSim = async (dt) => {
    const base = await page.evaluate(() => __promo.simTime());
    while ((await page.evaluate(() => __promo.simTime())) - base < dt) await sleep(15);
  };
  await actionFn({ waitSim });
  // Wait out remaining sim time if needed
  while ((await page.evaluate(() => __promo.simTime())) - tStart < simSec) await sleep(20);

  clearInterval(guardTimer);
  clearInterval(sampler);
  await cdp.send('Page.stopScreencast');
  await cdp.detach();

  const status = await page.evaluate(() => document.getElementById('status')?.textContent ?? '');
  console.log(`  captured ${frames.length} raw frames, sim=${((await page.evaluate(() => __promo.simTime())) - tStart).toFixed(2)}s | ${status.slice(0, 80)}`);

  // Retime captured frames onto steady 30 fps sim time + prepend hold frames
  const S = samples.filter((p, i, a) => i === 0 || p[1] >= a[i - 1][1]);
  const simAt = (w) => {
    if (!S.length) return 0;
    let lo = 0, hi = S.length - 1;
    if (w <= S[0][0]) return S[0][1];
    if (w >= S[hi][0]) return S[hi][1];
    while (hi - lo > 1) {
      const m = (lo + hi) >> 1;
      if (S[m][0] <= w) lo = m; else hi = m;
    }
    const k = (w - S[lo][0]) / (S[hi][0] - S[lo][0] || 1);
    return S[lo][1] + k * (S[hi][1] - S[lo][1]);
  };
  const ft = frames.map((fr) => simAt(fr.t));
  frames.forEach((fr, i) => writeFileSync(path.join(clipDir, `f${i}.jpg`), Buffer.from(fr.data, 'base64')));

  let list = '';
  const holdFrames = Math.round(holdSec * FPS);
  for (let k = 0; k < holdFrames; k++) {
    list += `file '${holdJpg}'\nduration ${(1 / FPS).toFixed(5)}\n`;
  }
  const s0 = ft[0] ?? tStart;
  const s1 = Math.min(ft.at(-1) ?? (s0 + simSec), s0 + simSec);
  let j = 0;
  for (let k = 0; s0 + k / FPS <= s1; k++) {
    const sk = s0 + k / FPS;
    while (j + 1 < frames.length && ft[j + 1] <= sk) j++;
    list += `file '${path.join(clipDir, `f${j}.jpg`)}'\nduration ${(1 / FPS).toFixed(5)}\n`;
  }
  list += `file '${path.join(clipDir, `f${j}.jpg`)}'\n`;
  const listFile = path.join(clipDir, 'list.txt');
  writeFileSync(listFile, list);

  const mp4 = path.join(WORK, `${name}.mp4`);
  execFileSync('/opt/homebrew/bin/ffmpeg', [
    '-y', '-loglevel', 'error',
    '-f', 'concat', '-safe', '0', '-i', listFile,
    '-vf', `fps=${FPS},scale=${W}:${H}:flags=lanczos,format=yuv420p`,
    '-c:v', 'libx264', '-preset', 'medium', '-crf', '16',
    mp4,
  ], { stdio: 'inherit' });
  return mp4;
}

// Smooth hose sweep helper in screen fractions [0..1] (y=0 top, y=1 bottom)
async function hoseSweep(page, mat, brushVal, pts, simDur, { aimDeg = 0, powerSteps = 0 } = {}) {
  await page.evaluate(([m, b]) => { __promo.hoseSetup(m, b); }, [mat, brushVal]);
  // Aim relative to current aim using keyboard (each step is 15 deg)
  const curAim = await page.evaluate(() => jpDebug.pad().aim);
  const diffSteps = Math.round(((aimDeg * Math.PI / 180) - curAim) / (Math.PI / 12));
  for (let i = 0; i < Math.abs(diffSteps); i++) await page.keyboard.press(diffSteps > 0 ? 'd' : 'a');
  // Adjust power relative to current level (target ~0..1)
  if (powerSteps !== 0) {
    for (let i = 0; i < Math.abs(powerSteps); i++) await page.keyboard.press(powerSteps > 0 ? 'w' : 's');
  }
  await page.mouse.move(pts[0][0] * W, pts[0][1] * H);
  await page.mouse.down();
  const t0 = await page.evaluate(() => __promo.simTime());
  const segs = Math.max(1, pts.length - 1);
  for (;;) {
    const u = Math.min(1, ((await page.evaluate(() => __promo.simTime())) - t0) / simDur);
    if (pts.length > 1) {
      const s = u * segs;
      const idx = Math.min(segs - 1, Math.floor(s));
      const f = s - idx;
      const x = pts[idx][0] + (pts[idx + 1][0] - pts[idx][0]) * f;
      const y = pts[idx][1] + (pts[idx + 1][1] - pts[idx][1]) * f;
      await page.mouse.move(x * W, y * H);
    }
    if (u >= 1) break;
    await sleep(16);
  }
  await page.mouse.up();
}

rmSync(WORK, { recursive: true, force: true });
mkdirSync(WORK, { recursive: true });

const { browser, page } = await openViewer();
const clips = [];

try {
  // ---------------------------------------------------------------------------
  // SCENE 1: "JELLY" in 5 contrasting real materials (water, sand, honey, ice, lava)
  // ---------------------------------------------------------------------------
  clips.push(await recordClip(page, '01-jelly', 0.7, 6.2, async () => {
    await page.evaluate(() => {
      __promo.setBackdrop('mountain');
      // Bold "JELLY" letters across the sky, each a different real material!
      __promo.word('JELLY', ['water', 'sand', 'honey', 'ice', 'lava'], 0.50, 0.62, 16);
      // Angled wooden & concrete catcher shelves underneath to create cascades & mixing
      __promo.rect('wood', 0.06, 0.24, 0.44, 0.27, { hang: true });
      __promo.rect('concrete', 0.54, 0.18, 0.94, 0.21, { hang: true });
    });
  }, async ({ waitSim }) => {
    await waitSim(2.3);
    // Sweep a hot lava jet from right to left across the ice & water splash -> huge steam!
    await hoseSweep(page, 'lava', 20, [[0.86, 0.28], [0.58, 0.34], [0.24, 0.42]], 1.7, { aimDeg: -35, powerSteps: 5 });
    await waitSim(2.0);
  }));

  // ---------------------------------------------------------------------------
  // SCENE 2: "MELT" (ice on steel grate) & "BURN" (crude/tar) thermal showcase
  // ---------------------------------------------------------------------------
  clips.push(await recordClip(page, '02-melt-burn', 0.65, 6.8, async () => {
    await page.evaluate(() => {
      __promo.setBackdrop('hall');
      // Steel grate bars across left side (gaps let melted water & lava drip through!)
      for (let i = 0; i < 6; i++) {
        const x0 = 0.05 + i * 0.075;
        __promo.rect('steel', x0, 0.40, x0 + 0.048, 0.43, { hang: true });
      }
      // "MELT" in frosty ice sitting right on the steel grate
      __promo.word('MELT', 'ice', 0.28, 0.57, 11);
      // Shallow concrete trough on the right holding "BURN" in crude + oil (ignites into roaring flames!)
      __promo.rect('concrete', 0.52, 0.02, 0.95, 0.05, { hang: true });
      __promo.rect('concrete', 0.52, 0.02, 0.54, 0.20, { hang: true });
      __promo.rect('concrete', 0.93, 0.02, 0.95, 0.20, { hang: true });
      __promo.word('BURN', ['crude', 'oil', 'crude', 'oil'], 0.74, 0.29, 11);
      // Pool of molten lava below the steel grate on the left so dripping water explodes into steam
      __promo.rect('lava', 0.04, 0.01, 0.48, 0.08);
    });
  }, async ({ waitSim }) => {
    // Pour glowing lava right across MELT (melting ice -> blue water + white steam!)
    await hoseSweep(page, 'lava', 20, [[0.10, 0.16], [0.43, 0.16]], 1.9, { aimDeg: 0, powerSteps: 2 });
    // Sweep lava directly into BURN trough -> roaring orange flames + rising dark smoke!
    await hoseSweep(page, 'lava', 18, [[0.58, 0.44], [0.87, 0.44]], 1.5, { aimDeg: 0, powerSteps: 3 });
    await waitSim(3.3);
  }));

  // ---------------------------------------------------------------------------
  // SCENE 3: Buoyancy Tank (mercury / water / oil / foam) + Rigid-Body Dominos
  // ---------------------------------------------------------------------------
  clips.push(await recordClip(page, '03-buoyancy', 0.65, 6.8, async () => {
    await page.evaluate(() => {
      __promo.setBackdrop('forest');
      // Right side: stratified density tank (concrete walls, open top)
      __promo.rect('concrete', 0.48, 0.0, 0.50, 0.56, { hang: true });
      __promo.rect('concrete', 0.94, 0.0, 0.96, 0.56, { hang: true });
      // 4 real SI density layers: mercury (13.6) -> water (1.0) -> oil (0.85) -> foam (0.1)
      __promo.rect('mercury', 0.505, 0.01, 0.935, 0.13);
      __promo.rect('water', 0.505, 0.14, 0.935, 0.35);
      __promo.rect('oil', 0.505, 0.36, 0.935, 0.46);
      __promo.rect('foam', 0.505, 0.47, 0.935, 0.54);

      // Left side: elevated wooden bridge leading into the tank
      __promo.rect('wood', 0.04, 0.58, 0.50, 0.62, { hang: true });
      // 6 closely-spaced falling rigid-body dominos so the cascade sweeps straight into the tank!
      const mats = ['wood', 'wood', 'wood', 'steel', 'wood', 'steel'];
      for (let i = 0; i < mats.length; i++) {
        const x0 = 0.14 + i * 0.056;
        __promo.rect(mats[i], x0, 0.625, x0 + 0.024, 0.85, { hang: false });
      }
      // Extra wood & steel blocks perched at the rim ready to plunge in!
      __promo.rect('steel', 0.465, 0.625, 0.505, 0.72, { hang: false });
      __promo.rect('wood', 0.465, 0.73, 0.505, 0.82, { hang: false });
    });
  }, async ({ waitSim }) => {
    await waitSim(0.25);
    // High-pressure water blast sweeps across the top of the dominos -> full cascade into the tank!
    await hoseSweep(page, 'water', 20, [[0.06, 0.22], [0.28, 0.22]], 1.6, { aimDeg: 80, powerSteps: 14 });
    await waitSim(4.7);
  }));

  // ---------------------------------------------------------------------------
  // SCENE 4: Grand Finale — Rigid-Body "PHYSICS" Smash into Twin Water/Lava Dam
  // ---------------------------------------------------------------------------
  clips.push(await recordClip(page, '04-physics', 0.7, 6.8, async () => {
    await page.evaluate(() => {
      __promo.setBackdrop('hall');
      // Twin reservoirs separated by an ice dam in the middle
      __promo.rect('ice', 0.48, 0.01, 0.52, 0.30);
      __promo.rect('water', 0.02, 0.01, 0.47, 0.28);
      __promo.rect('lava', 0.53, 0.01, 0.98, 0.28);
      // Giant bold "PHYSICS" stamped as individual falling rigid bodies (wood, steel, concrete)!
      __promo.word('PHYSICS', ['wood', 'steel', 'concrete', 'wood', 'steel', 'concrete', 'wood'], 0.50, 0.70, 12, { hang: false });
    });
  }, async ({ waitSim }) => {
    await waitSim(2.2);
    // Blast liquid nitrogen from the left to freeze the crashing wave into ice + fog!
    await hoseSweep(page, 'liquid nitrogen', 22, [[0.10, 0.34], [0.22, 0.44]], 1.6, { aimDeg: 45, powerSteps: 6 });
    // Counter-blast glowing lava from the right!
    await hoseSweep(page, 'lava', 22, [[0.90, 0.34], [0.76, 0.44]], 1.5, { aimDeg: -45, powerSteps: 6 });
    await waitSim(1.5);
  }));
} finally {
  await browser.close();
}

// Concatenate clips with crisp 0.25s crossfades and add a clean minimal pixel-style outro tag in the final 3 seconds
console.log('\n=== Assembling final X promo MP4 ===');
const concatFile = path.join(WORK, 'all.txt');
writeFileSync(concatFile, clips.map((c) => `file '${c}'`).join('\n') + '\n');

const rawMerged = path.join(WORK, 'merged.mp4');
execFileSync('/opt/homebrew/bin/ffmpeg', [
  '-y', '-loglevel', 'error',
  '-f', 'concat', '-safe', '0', '-i', concatFile,
  '-c', 'copy',
  rawMerged,
], { stdio: 'inherit' });

const durStr = execFileSync('/opt/homebrew/bin/ffprobe', [
  '-v', 'error', '-show_entries', 'format=duration', '-of', 'default=noprint_wrappers=1:nokey=1', rawMerged,
]).toString().trim();
const totalDur = parseFloat(durStr) || 29;
console.log(`Total duration: ${totalDur.toFixed(2)}s`);

// Generate a crisp transparent pixel-style outro bar PNG via Pillow and composite over the final 3.2 seconds.
const bannerPng = path.join(WORK, 'banner.png');
execFileSync('python3', ['-c', `
from PIL import Image, ImageDraw, ImageFont
img = Image.new('RGBA', (${W}, ${H}), (0, 0, 0, 0))
d = ImageDraw.Draw(img)
y0 = ${H} - 66
d.rectangle([0, y0, ${W}, ${H}], fill=(13, 15, 20, 224))
d.rectangle([0, y0 - 2, ${W}, y0], fill=(255, 210, 63, 255))
try:
    f1 = ImageFont.truetype('/System/Library/Fonts/Menlo.ttc', 24)
    f2 = ImageFont.truetype('/System/Library/Fonts/Menlo.ttc', 22)
except Exception:
    f1 = f2 = ImageFont.load_default()
d.text((34, y0 + 18), 'JELLY PHYSICS', fill=(255, 210, 63, 255), font=f1)
url = 'solarise.dev/apps/jelly-physics'
bb = d.textbbox((0, 0), url, font=f2)
d.text((${W} - (bb[2] - bb[0]) - 34, y0 + 20), url, fill=(223, 226, 232, 255), font=f2)
img.save('${bannerPng}')
`]);

const tShow = Math.max(0, totalDur - 3.4).toFixed(2);
execFileSync('/opt/homebrew/bin/ffmpeg', [
  '-y', '-loglevel', 'error',
  '-i', rawMerged,
  '-loop', '1', '-i', bannerPng,
  '-filter_complex', `[0:v][1:v]overlay=0:0:enable='gte(t,${tShow})':shortest=1,fade=t=out:st=${(totalDur - 0.35).toFixed(2)}:d=0.35,scale=in_range=full:out_range=tv,format=yuv420p[v]`,
  '-map', '[v]',
  '-c:v', 'libx264', '-profile:v', 'high', '-level', '4.1', '-preset', 'slow', '-crf', '18',
  '-color_range', 'tv', '-movflags', '+faststart',
  OUT,
], { stdio: 'inherit' });

// Also render a 4x3 contact sheet so we can visually inspect every single scene!
const sheet = path.join(WORK, 'contact-sheet.png');
execFileSync('/opt/homebrew/bin/ffmpeg', [
  '-y', '-loglevel', 'error',
  '-i', OUT,
  '-vf', `fps=12/${totalDur.toFixed(2)},scale=420:-1,tile=4x3`,
  '-frames:v', '1',
  sheet,
], { stdio: 'inherit' });

console.log(`\nDONE: ${OUT}`);
console.log(`SHEET: ${sheet}`);
