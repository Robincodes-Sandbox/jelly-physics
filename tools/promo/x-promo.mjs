// X / Twitter promo video for Jelly Physics (v2):
// Ultra-res (1.25 cm) WebGPU capture with sleek typography rendered in solarise.dev's Inter Tight sans font.
// 4 clever scenes: JELLY in 5 materials, MELT/BURN thermal showcase, buoyancy dominos, and PHYSICS rigid-body dam smash.
//
// Usage: node tools/promo/x-promo.mjs [out.mp4]

import { chromium } from '/Users/robin/Projects/node_modules/playwright/index.mjs';
import { readFileSync, writeFileSync, mkdirSync, rmSync, existsSync } from 'node:fs';
import { execFileSync } from 'node:child_process';
import path from 'node:path';

const W = 1280, H = 720, FPS = 30;
const URL = process.env.JELLY_URL ?? 'https://pixel-game-4-upload.projects.localhost/';
const OUT = path.resolve(process.argv[2] ?? path.join(new globalThis.URL('.', import.meta.url).pathname, 'jelly-physics-x-promo.mp4'));
const WORK = path.join(new globalThis.URL('.', import.meta.url).pathname, '.x-promo-work');

const FONT_TIGHT_PATH = '/Users/robin/Work/sol-sep-26/src/fonts/inter-tight.woff2';
const FONT_INTER_PATH = '/Users/robin/Work/sol-sep-26/src/fonts/inter.woff2';
const fontTightB64 = existsSync(FONT_TIGHT_PATH) ? readFileSync(FONT_TIGHT_PATH).toString('base64') : '';
const fontInterB64 = existsSync(FONT_INTER_PATH) ? readFileSync(FONT_INTER_PATH).toString('base64') : '';

const HIDE_UI_CSS = `
body > canvas, body > span, header, #tools, #intro-card, #pause-sign, #mob-bar, #mob-tour, #mob-tune,
#info, #branch-notes, #note, #ask, #notice, .pane .label, .pane canvas.over, #app-credit, #app-loading {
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

  // Load solarise.dev's Inter Tight & Inter directly into document.fonts for crisp vector-rasterized material letters.
  await page.evaluate(async ([tightB64, interB64]) => {
    const load = async (name, b64, weight) => {
      if (!b64) return;
      const bin = Uint8Array.from(atob(b64), (c) => c.charCodeAt(0));
      const face = new FontFace(name, bin, { weight, style: 'normal' });
      await face.load();
      document.fonts.add(face);
    };
    await load('Inter Tight', tightB64, '500 700');
    await load('Inter', interB64, '400 600');
    await document.fonts.ready;
  }, [fontTightB64, fontInterB64]);

  // Switch to ultra quality (density = 3, 1.25 cm pixels, ~1200x675 world!) for silky, non-chonky letter curves & detail.
  await page.evaluate(() => {
    const opt = document.querySelector('#res [data-value="3"]');
    if (opt && !opt.classList.contains('on')) {
      opt.click();
      setTimeout(() => document.getElementById('ask-yes')?.click(), 40);
    }
  });
  await page.waitForFunction(() => {
    const lbl = document.getElementById('label')?.textContent ?? '';
    return lbl.includes('1.25 cm') && globalThis.jpDebug?.view?.();
  }, null, { timeout: 30000 });
  await sleep(300);

  // Install stamping & typography helpers inside the page.
  await page.evaluate(() => {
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
        const btn = [...document.querySelectorAll('#bkd [role=option], #bkd-btns button')].find((b) => b.dataset.value === name);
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
      setHold(on) {
        jpDebug.view()?.set_hold_matter?.(on);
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
      // Stamp a filled rectangle in fractional world coords [fx0..fx1, fy0..fy1] (fy=0 floor, fy=1 top).
      rect(mat, fx0, fy0, fx1, fy1, { hang = false, compact = 0.5, temp = NaN } = {}) {
        const d = this.dims();
        const view = jpDebug.view();
        const id = this.matId(mat);
        const ix0 = Math.round(d.x0 + 12 + fx0 * (d.w - 24));
        const iy0 = Math.round(d.y0 + 12 + fy0 * (d.h - 24));
        const ix1 = Math.round(d.x0 + 12 + fx1 * (d.w - 24));
        const iy1 = Math.round(d.y0 + 12 + fy1 * (d.h - 24));
        const rw = Math.max(2, ix1 - ix0), rh = Math.max(2, iy1 - iy0);
        const mask = new Uint8Array(rw * rh).fill(1);
        return JSON.parse(view.shape(id, ix0, iy0, rw, rh, mask, compact, compact, temp, temp, hang));
      },
      // Stamp a sleek angled ramp (thickness in world pixels) from (fx0, fy0) to (fx1, fy1).
      ramp(mat, fx0, fy0, fx1, fy1, thickPx = 10, { hang = true } = {}) {
        const d = this.dims();
        const view = jpDebug.view();
        const id = this.matId(mat);
        const ax = Math.round(d.x0 + 12 + fx0 * (d.w - 24));
        const ay = Math.round(d.y0 + 12 + fy0 * (d.h - 24));
        const bx = Math.round(d.x0 + 12 + fx1 * (d.w - 24));
        const by = Math.round(d.y0 + 12 + fy1 * (d.h - 24));
        const pad = Math.ceil(thickPx);
        const x0 = Math.min(ax, bx) - pad, x1 = Math.max(ax, bx) + pad;
        const y0 = Math.min(ay, by) - pad, y1 = Math.max(ay, by) + pad;
        const rw = x1 - x0 + 1, rh = y1 - y0 + 1;
        const mask = new Uint8Array(rw * rh);
        const dx = bx - ax, dy = by - ay, len2 = Math.max(1, dx * dx + dy * dy);
        const half = thickPx * 0.5;
        for (let y = 0; y < rh; y++) {
          const wy = y0 + y;
          for (let x = 0; x < rw; x++) {
            const wx = x0 + x;
            const t = Math.max(0, Math.min(1, ((wx - ax) * dx + (wy - ay) * dy) / len2));
            const px = ax + t * dx, py = ay + t * dy;
            if (Math.hypot(wx - px, wy - py) <= half) mask[y * rw + x] = 1;
          }
        }
        return JSON.parse(view.shape(id, x0, y0, rw, rh, mask, 0.5, 0.5, NaN, NaN, hang));
      },
      // Stamp a word rendered in solarise.dev's crisp Inter Tight sans font!
      // Each character is individually rasterized to an exact glyph mask with proportional kerning & tracking,
      // then stamped as its own material (or its own independent rigid body when hang=false on a solid).
      word(text, mats, fcx, fcy, fontPx, { hang = false, compact = 0.5, temp = NaN, tracking = 0.04, weight = 600 } = {}) {
        const d = this.dims();
        const view = jpDebug.view();
        const font = `${weight} ${fontPx}px "Inter Tight", "Inter", system-ui, sans-serif`;
        const probe = document.createElement('canvas');
        probe.width = 16; probe.height = 16;
        const pctx = probe.getContext('2d');
        pctx.font = font;

        // Measure each character's advance + proportional kerning
        const trackPx = fontPx * tracking;
        const chars = [...text];
        const advances = chars.map((ch) => pctx.measureText(ch).width);
        const totalW = advances.reduce((a, b) => a + b, 0) + Math.max(0, chars.length - 1) * trackPx;

        // Measure cap height / ascent using 'H' so vertical centering is optically exact
        const hMet = pctx.measureText('H');
        const capH = (hMet.actualBoundingBoxAscent || fontPx * 0.72);
        const centerX = d.x0 + 12 + fcx * (d.w - 24);
        const centerY = d.y0 + 12 + fcy * (d.h - 24);
        const baseWorldY = Math.round(centerY - capH / 2);

        const pad = Math.ceil(fontPx * 0.25);
        const cw = Math.ceil(fontPx * 1.4) + pad * 2;
        const chH = Math.ceil(fontPx * 1.4) + pad * 2;
        const cv = document.createElement('canvas');
        cv.width = cw; cv.height = chH;
        const ctx = cv.getContext('2d', { willReadFrequently: true });

        let cursorX = centerX - totalW / 2;
        const out = [];
        for (let i = 0; i < chars.length; i++) {
          const ch = chars[i];
          const adv = advances[i];
          if (ch !== ' ') {
            ctx.clearRect(0, 0, cw, chH);
            ctx.font = font;
            ctx.fillStyle = '#fff';
            ctx.textBaseline = 'alphabetic';
            const drawX = pad;
            const drawY = chH - pad;
            ctx.fillText(ch, drawX, drawY);
            const img = ctx.getImageData(0, 0, cw, chH).data;
            let minX = cw, maxX = -1, minY = chH, maxY = -1;
            for (let y = 0; y < chH; y++) {
              for (let x = 0; x < cw; x++) {
                if (img[(y * cw + x) * 4 + 3] >= 115) {
                  if (x < minX) minX = x;
                  if (x > maxX) maxX = x;
                  if (y < minY) minY = y;
                  if (y > maxY) maxY = y;
                }
              }
            }
            if (maxX >= minX && maxY >= minY) {
              const rw = maxX - minX + 1;
              const rh = maxY - minY + 1;
              const mask = new Uint8Array(rw * rh);
              // Flip canvas y-down into world y-up
              for (let y = 0; y < rh; y++) {
                const sy = maxY - y;
                for (let x = 0; x < rw; x++) {
                  const sx = minX + x;
                  if (img[(sy * cw + sx) * 4 + 3] >= 115) mask[y * rw + x] = 1;
                }
              }
              const ix0 = Math.round(cursorX + (minX - drawX));
              const iy0 = Math.round(baseWorldY + (drawY - maxY));
              const mName = Array.isArray(mats) ? mats[i % mats.length] : mats;
              const id = this.matId(mName);
              out.push(JSON.parse(view.shape(id, ix0, iy0, rw, rh, mask, compact, compact, temp, temp, hang)));
            }
          }
          cursorX += adv + trackPx;
        }
        return out;
      },
      hoseSetup(mat, brushVal) {
        const btn = [...document.querySelectorAll('#palette button')].find((b) => b.textContent === mat);
        if (btn) btn.click();
        const s = document.getElementById('brush');
        s.value = String(brushVal);
        s.dispatchEvent(new Event('change'));
      },
    };
  });

  return { browser, page };
}

async function renderOutroBanner(browser, outPng) {
  const page = await browser.newPage({ viewport: { width: W, height: H }, deviceScaleFactor: 1 });
  await page.setContent(`<!doctype html>
  <style>
    @font-face { font-family:'Inter Tight'; font-weight:500 700; src:url(data:font/woff2;base64,${fontTightB64}) format('woff2'); }
    @font-face { font-family:'Inter'; font-weight:400 600; src:url(data:font/woff2;base64,${fontInterB64}) format('woff2'); }
    html, body { margin: 0; width: ${W}px; height: ${H}px; background: transparent; overflow: hidden; }
    .bar {
      position: fixed; left: 0; right: 0; bottom: 0; height: 64px;
      background: rgba(13, 15, 20, 0.88);
      border-top: 2px solid #ffd23f;
      display: flex; align-items: center; justify-content: space-between;
      padding: 0 36px; box-sizing: border-box;
    }
    .title {
      font: 600 26px/1 'Inter Tight', 'Inter', system-ui, sans-serif;
      letter-spacing: -0.02em;
      color: #ffffff;
    }
    .title span { color: #ffd23f; }
    .url {
      font: 500 20px/1 'Inter', system-ui, sans-serif;
      letter-spacing: -0.01em;
      color: #dfe2e8;
    }
  </style>
  <div class="bar">
    <div class="title"><span>Jelly</span> Physics</div>
    <div class="url">solarise.dev/apps/jelly-physics</div>
  </div>`);
  await page.evaluate(() => document.fonts.ready);
  await page.screenshot({ path: outPng, omitBackground: true });
  await page.close();
}

async function recordClip(page, name, holdSec, simSec, setupFn, actionFn) {
  console.log(`\n=== Recording scene: ${name} ===`);
  await page.evaluate(() => { __promo.restart(); });
  await page.waitForFunction(() => globalThis.jpDebug?.view?.() && __promo.particles() === 0, null, { timeout: 15000 });
  await page.evaluate(() => { __promo.setPaused(true); __promo.setHold(true); });
  await sleep(140);

  await setupFn();
  // Step 4 held ticks so large ultra-res shapes finish uploading into the GPU particle buffer before frame 1.
  await page.evaluate(() => { for (let i = 0; i < 4; i++) __promo.stepOne(); __promo.present(); });
  await sleep(160);

  const clipDir = path.join(WORK, name);
  rmSync(clipDir, { recursive: true, force: true });
  mkdirSync(clipDir, { recursive: true });

  const holdJpg = path.join(clipDir, 'hold.jpg');
  await page.screenshot({ path: holdJpg, type: 'jpeg', quality: 94 });

  const frames = [];
  const samples = [];
  const cdp = await page.context().newCDPSession(page);
  cdp.on('Page.screencastFrame', ({ data, metadata, sessionId }) => {
    frames.push({ t: metadata.timestamp, data });
    cdp.send('Page.screencastFrameAck', { sessionId }).catch(() => {});
  });
  await cdp.send('Page.startScreencast', { format: 'jpeg', quality: 92, maxWidth: W, maxHeight: H, everyNthFrame: 1 });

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

  // Unpause with hold_matter=true: backdrop snow/embers/leaves + water caustics + lava glow animate LIVE
  // for `holdSec` (1.25s) while the letters stay suspended in mid-air, then release into full falling physics!
  const tStart = await page.evaluate(() => __promo.simTime());
  await page.evaluate(() => { __promo.setPaused(false); });
  const waitSim = async (dt) => {
    const base = await page.evaluate(() => __promo.simTime());
    while ((await page.evaluate(() => __promo.simTime())) - base < dt) await sleep(15);
  };
  await waitSim(holdSec);
  await page.evaluate(() => { __promo.setHold(false); });
  const tRelease = await page.evaluate(() => __promo.simTime());
  await actionFn({ waitSim });
  while ((await page.evaluate(() => __promo.simTime())) - tRelease < simSec) await sleep(20);

  clearInterval(guardTimer);
  clearInterval(sampler);
  await cdp.send('Page.stopScreencast');
  await cdp.detach();

  const status = await page.evaluate(() => document.getElementById('status')?.textContent ?? '');
  console.log(`  captured ${frames.length} raw frames, sim=${((await page.evaluate(() => __promo.simTime())) - tStart).toFixed(2)}s | ${status.slice(0, 90)}`);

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
  const totalSim = holdSec + simSec;
  const s0 = ft[0] ?? tStart;
  const s1 = Math.min(ft.at(-1) ?? (s0 + totalSim), s0 + totalSim);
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

async function hoseSweep(page, mat, brushVal, pts, simDur, { aimDeg = 0, powerSteps = 0 } = {}) {
  await page.evaluate(([m, b]) => { __promo.hoseSetup(m, b); }, [mat, brushVal]);
  const curAim = await page.evaluate(() => jpDebug.pad().aim);
  const diffSteps = Math.round(((aimDeg * Math.PI / 180) - curAim) / (Math.PI / 12));
  for (let i = 0; i < Math.abs(diffSteps); i++) await page.keyboard.press(diffSteps > 0 ? 'd' : 'a');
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
const bannerPng = path.join(WORK, 'banner.png');

try {
  await renderOutroBanner(browser, bannerPng);

  // ---------------------------------------------------------------------------
  // SCENE 1: "JELLY" in crisp Inter Tight sans, 5 real materials + graceful funnel ramps
  // ---------------------------------------------------------------------------
  clips.push(await recordClip(page, '01-jelly', 1.25, 6.0, async () => {
    await page.evaluate(() => {
      __promo.setBackdrop('mountain');
      __promo.word('JELLY', ['water', 'sand', 'honey', 'ice', 'lava'], 0.50, 0.65, 225, { tracking: 0.05 });
      // Sleek thin angled funnels guiding the colliding materials cleanly toward the centre
      __promo.ramp('wood', 0.08, 0.34, 0.43, 0.24, 11);
      __promo.ramp('concrete', 0.92, 0.34, 0.57, 0.24, 11);
    });
  }, async ({ waitSim }) => {
    await waitSim(2.2);
    await hoseSweep(page, 'lava', 14, [[0.84, 0.24], [0.56, 0.32], [0.24, 0.40]], 1.7, { aimDeg: -35, powerSteps: 6 });
    await waitSim(2.0);
  }));

  // ---------------------------------------------------------------------------
  // SCENE 2: "MELT" (ice on fine steel grate) & "BURN" (crude/oil) thermal showcase
  // ---------------------------------------------------------------------------
  clips.push(await recordClip(page, '02-melt-burn', 1.25, 6.4, async () => {
    await page.evaluate(() => {
      __promo.setBackdrop('hall');
      // Fine architectural steel grate (9 slim bars)
      for (let i = 0; i < 9; i++) {
        const x0 = 0.05 + i * 0.048;
        __promo.rect('steel', x0, 0.42, x0 + 0.030, 0.436, { hang: true });
      }
      __promo.word('MELT', 'ice', 0.265, 0.56, 152, { tracking: 0.04 });

      // Sleek thin concrete basin on right holding crisp "BURN" in crude & oil
      __promo.rect('concrete', 0.52, 0.015, 0.95, 0.032, { hang: true });
      __promo.rect('concrete', 0.52, 0.015, 0.532, 0.17, { hang: true });
      __promo.rect('concrete', 0.938, 0.015, 0.95, 0.17, { hang: true });
      __promo.word('BURN', ['crude', 'oil', 'crude', 'oil'], 0.735, 0.23, 152, { tracking: 0.04 });

      // Shallow glowing lava pool underneath the grate so melting ice triggers huge rising steam plumes
      __promo.rect('lava', 0.04, 0.01, 0.48, 0.065);
    });
  }, async ({ waitSim }) => {
    await hoseSweep(page, 'lava', 14, [[0.09, 0.16], [0.43, 0.16]], 1.8, { aimDeg: 0, powerSteps: 2 });
    await hoseSweep(page, 'lava', 12, [[0.58, 0.42], [0.87, 0.42]], 1.5, { aimDeg: 0, powerSteps: 3 });
    await waitSim(3.1);
  }));

  // ---------------------------------------------------------------------------
  // SCENE 3: Stratified Density Tank (water / oil / foam) + Sleek Slim Rigid-Body Dominos
  // ---------------------------------------------------------------------------
  clips.push(await recordClip(page, '03-buoyancy', 1.1, 6.2, async () => {
    await page.evaluate(() => {
      __promo.setBackdrop('forest');
      // Sleek thin concrete tank walls
      __promo.rect('concrete', 0.485, 0.0, 0.498, 0.55, { hang: true });
      __promo.rect('concrete', 0.942, 0.0, 0.955, 0.55, { hang: true });
      // 3 crisp immiscible density layers: brine/water -> golden oil -> white foam (steel sinks, wood floats!)
      __promo.rect('water', 0.50, 0.01, 0.94, 0.28);
      __promo.rect('oil', 0.50, 0.288, 0.94, 0.42);
      __promo.rect('foam', 0.50, 0.428, 0.94, 0.51);

      // Sleek wooden bridge + 7 tall slim dominos (wood leading into steel, plunging straight into the tank!)
      __promo.rect('wood', 0.04, 0.575, 0.498, 0.596, { hang: true });
      const mats = ['wood', 'wood', 'wood', 'steel', 'wood', 'steel', 'wood'];
      for (let i = 0; i < mats.length; i++) {
        const x0 = 0.12 + i * 0.048;
        __promo.rect(mats[i], x0, 0.60, x0 + 0.016, 0.84, { hang: false });
      }
      // Small steel + wood cubes right at the lip
      __promo.rect('steel', 0.46, 0.60, 0.492, 0.68, { hang: false });
      __promo.rect('wood', 0.46, 0.688, 0.492, 0.768, { hang: false });
    });
  }, async ({ waitSim }) => {
    await waitSim(0.15);
    await hoseSweep(page, 'water', 10, [[0.06, 0.23], [0.24, 0.23]], 1.4, { aimDeg: 80, powerSteps: 3 });
    await waitSim(4.5);
  }));

  // ---------------------------------------------------------------------------
  // SCENE 4: "PHYSICS" Rigid Solid Sans Letters Smashing Twin Water / Lava Dam
  // ---------------------------------------------------------------------------
  clips.push(await recordClip(page, '04-physics', 1.25, 6.4, async () => {
    await page.evaluate(() => {
      __promo.setBackdrop('hall');
      // Slim ice dam separating water (left) and lava (right)
      __promo.rect('ice', 0.488, 0.01, 0.512, 0.29);
      __promo.rect('water', 0.02, 0.01, 0.483, 0.27);
      __promo.rect('lava', 0.517, 0.01, 0.98, 0.27);
      // Crisp Inter Tight rigid-body letters (each letter tumbles & splashes independently!)
      __promo.word('PHYSICS', ['wood', 'steel', 'concrete', 'wood', 'steel', 'concrete', 'wood'], 0.50, 0.70, 178, { hang: false, tracking: 0.04 });
    });
  }, async ({ waitSim }) => {
    await waitSim(2.2);
    await hoseSweep(page, 'liquid nitrogen', 16, [[0.10, 0.34], [0.24, 0.44]], 1.6, { aimDeg: 45, powerSteps: 6 });
    await hoseSweep(page, 'lava', 16, [[0.90, 0.34], [0.76, 0.44]], 1.5, { aimDeg: -45, powerSteps: 6 });
    await waitSim(1.5);
  }));
} finally {
  await browser.close();
}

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

const tShow = Math.max(0, totalDur - 3.5).toFixed(2);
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
