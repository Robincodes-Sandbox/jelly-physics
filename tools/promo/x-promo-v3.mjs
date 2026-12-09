// X / Twitter promo video for Jelly Physics (v3 — Architectural & Sculptural Edition):
// Ultra-res (1.25 cm) WebGPU capture with solarise.dev's Inter Tight / Inter typography,
// live 1.25s gravity-hold openings, zero hoses, symmetrical architectural compositions,
// curated color palettes, and smooth crossfades between 4 sculptural physics scenes.
//
// Usage: node tools/promo/x-promo-v3.mjs [out.mp4]

import { chromium } from '/Users/robin/Projects/node_modules/playwright/index.mjs';
import { readFileSync, writeFileSync, mkdirSync, rmSync, existsSync } from 'node:fs';
import { execFileSync } from 'node:child_process';
import path from 'node:path';

const W = 1280, H = 720, FPS = 30;
const URL = process.env.JELLY_URL ?? 'https://pixel-game-4-upload.projects.localhost/';
const OUT = path.resolve(process.argv[2] ?? path.join(new globalThis.URL('.', import.meta.url).pathname, 'jelly-physics-x-promo-v3.mp4'));
const WORK = path.join(new globalThis.URL('.', import.meta.url).pathname, '.x-promo-v3-work');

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

  // Switch to ultra quality (density = 3, 1.25 cm fine pixels)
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

  await page.evaluate(() => {
    globalThis.__promo = {
      dims() {
        const { jp, h } = jpDebug.cpu();
        return { x0: jp.jp_view_x0(h), y0: jp.jp_view_y0(h), w: jp.jp_width(h), h: jp.jp_height(h) };
      },
      toPx(fx, fy) {
        const d = this.dims();
        return [
          Math.round(d.x0 + 12 + fx * (d.w - 24)),
          Math.round(d.y0 + 12 + fy * (d.h - 24)),
        ];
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
      restart() { document.getElementById('restart').click(); },
      stepOne() { jpDebug.view()?.frame(1, 0, 0, false, false, 8, 1, 0, 0); },
      setHold(on) { jpDebug.view()?.set_hold_matter?.(on); },
      present() { jpDebug.view()?.present(); },
      simTime() { return jpDebug.view()?.seconds?.() ?? 0; },
      particles() { return jpDebug.view()?.particles?.() ?? 0; },

      // Filled rectangle in fractional inner-world coords (fy=0 floor, fy=1 top).
      rect(mat, fx0, fy0, fx1, fy1, { hang = false, compact = 0.5, temp = NaN } = {}) {
        const [ix0, iy0] = this.toPx(fx0, fy0);
        const [ix1, iy1] = this.toPx(fx1, fy1);
        const rw = Math.max(2, ix1 - ix0), rh = Math.max(2, iy1 - iy0);
        const mask = new Uint8Array(rw * rh).fill(1);
        return JSON.parse(jpDebug.view().shape(this.matId(mat), ix0, iy0, rw, rh, mask, compact, compact, temp, temp, hang));
      },

      // Sculpted circle/disc (for steel spheres, pillars, rounded architecture).
      circle(mat, fcx, fcy, radPx, { hang = false, compact = 0.5, temp = NaN } = {}) {
        const [cx, cy] = this.toPx(fcx, fcy);
        const r = Math.max(3, Math.round(radPx));
        const rw = r * 2 + 1, rh = r * 2 + 1;
        const mask = new Uint8Array(rw * rh);
        for (let y = 0; y < rh; y++) {
          for (let x = 0; x < rw; x++) {
            if (Math.hypot(x - r, y - r) <= r + 0.25) mask[y * rw + x] = 1;
          }
        }
        return JSON.parse(jpDebug.view().shape(this.matId(mat), cx - r, cy - r, rw, rh, mask, compact, compact, temp, temp, hang));
      },

      // Smooth geometric triangle / pyramid (apex at (fxApex, fyApex), base from fxL..fxR at fyBase).
      triangle(mat, fxL, fxR, fyBase, fxApex, fyApex, { hang = false, compact = 0.5, temp = NaN } = {}) {
        const [ax, ay] = this.toPx(fxL, fyBase);
        const [bx, by] = this.toPx(fxR, fyBase);
        const [cx, cy] = this.toPx(fxApex, fyApex);
        const x0 = Math.min(ax, bx, cx), x1 = Math.max(ax, bx, cx);
        const y0 = Math.min(ay, by, cy), y1 = Math.max(ay, by, cy);
        const rw = Math.max(2, x1 - x0 + 1), rh = Math.max(2, y1 - y0 + 1);
        const mask = new Uint8Array(rw * rh);
        const cross = (px, py, qx, qy, rx, ry) => (qx - px) * (ry - py) - (qy - py) * (rx - px);
        for (let y = 0; y < rh; y++) {
          const wy = y0 + y;
          for (let x = 0; x < rw; x++) {
            const wx = x0 + x;
            const d1 = cross(wx, wy, ax, ay, bx, by);
            const d2 = cross(wx, wy, bx, by, cx, cy);
            const d3 = cross(wx, wy, cx, cy, ax, ay);
            const hasNeg = (d1 < 0) || (d2 < 0) || (d3 < 0);
            const hasPos = (d1 > 0) || (d2 > 0) || (d3 > 0);
            if (!(hasNeg && hasPos)) mask[y * rw + x] = 1;
          }
        }
        return JSON.parse(jpDebug.view().shape(this.matId(mat), x0, y0, rw, rh, mask, compact, compact, temp, temp, hang));
      },

      // Crisp architectural line/segment with rounded ends (thickPx world pixels).
      beam(mat, fx0, fy0, fx1, fy1, thickPx = 10, { hang = true } = {}) {
        const [ax, ay] = this.toPx(fx0, fy0);
        const [bx, by] = this.toPx(fx1, fy1);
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
            if (Math.hypot(wx - (ax + t * dx), wy - (ay + t * dy)) <= half) mask[y * rw + x] = 1;
          }
        }
        return JSON.parse(jpDebug.view().shape(this.matId(mat), x0, y0, rw, rh, mask, 0.5, 0.5, NaN, NaN, hang));
      },

      // Sculpted U-shaped shallow chalice / fountain bowl centered at (fcx, fyBot), open top with graceful angled walls.
      chalice(mat, fcx, fyBot, halfW, rimH, flared = 0.025, thickPx = 9) {
        const xL = fcx - halfW, xR = fcx + halfW;
        this.beam(mat, xL, fyBot, xR, fyBot, thickPx, { hang: true });
        this.beam(mat, xL, fyBot, xL - flared, fyBot + rimH, thickPx, { hang: true });
        this.beam(mat, xR, fyBot, xR + flared, fyBot + rimH, thickPx, { hang: true });
      },

      // Crisp Inter Tight typography stamped letter-by-letter into real physics materials.
      word(text, mats, fcx, fcy, fontPx, { hang = false, compact = 0.5, temp = NaN, tracking = 0.06, weight = 600 } = {}) {
        const d = this.dims();
        const view = jpDebug.view();
        const font = `${weight} ${fontPx}px "Inter Tight", "Inter", system-ui, sans-serif`;
        const probe = document.createElement('canvas');
        probe.width = 16; probe.height = 16;
        const pctx = probe.getContext('2d');
        pctx.font = font;

        const trackPx = fontPx * tracking;
        const chars = [...text];
        const advances = chars.map((ch) => pctx.measureText(ch).width);
        const totalW = advances.reduce((a, b) => a + b, 0) + Math.max(0, chars.length - 1) * trackPx;

        const hMet = pctx.measureText('H');
        const capH = hMet.actualBoundingBoxAscent || fontPx * 0.72;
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
            const drawX = pad, drawY = chH - pad;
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
              const rw = maxX - minX + 1, rh = maxY - minY + 1;
              const mask = new Uint8Array(rw * rh);
              for (let y = 0; y < rh; y++) {
                const sy = maxY - y;
                for (let x = 0; x < rw; x++) {
                  if (img[(sy * cw + (minX + x)) * 4 + 3] >= 115) mask[y * rw + x] = 1;
                }
              }
              const ix0 = Math.round(cursorX + (minX - drawX));
              const iy0 = Math.round(baseWorldY + (drawY - maxY));
              const mName = Array.isArray(mats) ? mats[i % mats.length] : mats;
              out.push(JSON.parse(view.shape(this.matId(mName), ix0, iy0, rw, rh, mask, compact, compact, temp, temp, hang)));
            }
          }
          cursorX += adv + trackPx;
        }
        return out;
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
      position: fixed; left: 0; right: 0; bottom: 0; height: 62px;
      background: linear-gradient(to top, rgba(10,12,16,0.92), rgba(10,12,16,0.72));
      border-top: 1px solid rgba(255, 255, 255, 0.16);
      display: flex; align-items: center; justify-content: space-between;
      padding: 0 40px; box-sizing: border-box;
    }
    .title {
      font: 600 24px/1 'Inter Tight', 'Inter', system-ui, sans-serif;
      letter-spacing: -0.02em;
      color: #ffffff;
    }
    .title span { color: #ffd23f; }
    .url {
      font: 500 18px/1 'Inter', system-ui, sans-serif;
      letter-spacing: -0.01em;
      color: rgba(223, 226, 232, 0.92);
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

async function recordClip(page, name, holdSec, simSec, setupFn) {
  console.log(`\n=== Recording scene: ${name} ===`);
  await page.evaluate(() => { __promo.restart(); });
  await page.waitForFunction(() => globalThis.jpDebug?.view?.() && __promo.particles() === 0, null, { timeout: 15000 });
  await page.evaluate(() => { __promo.setPaused(true); __promo.setHold(true); });
  await sleep(140);

  await setupFn();
  // Step 5 held ticks so large ultra-res shapes finish uploading into GPU buffers before frame 1.
  await page.evaluate(() => { for (let i = 0; i < 5; i++) __promo.stepOne(); __promo.present(); });
  await sleep(160);

  const clipDir = path.join(WORK, name);
  rmSync(clipDir, { recursive: true, force: true });
  mkdirSync(clipDir, { recursive: true });

  await page.screenshot({ path: path.join(clipDir, 'hold.jpg'), type: 'jpeg', quality: 94 });

  const frames = [];
  const samples = [];
  const cdp = await page.context().newCDPSession(page);
  cdp.on('Page.screencastFrame', ({ data, metadata, sessionId }) => {
    frames.push({ t: metadata.timestamp, data });
    cdp.send('Page.screencastFrameAck', { sessionId }).catch(() => {});
  });
  await cdp.send('Page.startScreencast', { format: 'jpeg', quality: 93, maxWidth: W, maxHeight: H, everyNthFrame: 1 });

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

  const tStart = await page.evaluate(() => __promo.simTime());
  if (holdSec <= 0) {
    await page.evaluate(() => { __promo.setHold(false); __promo.setPaused(false); });
  } else {
    await page.evaluate(() => { __promo.setPaused(false); });
    const waitSim = async (dt) => {
      const base = await page.evaluate(() => __promo.simTime());
      while ((await page.evaluate(() => __promo.simTime())) - base < dt) await sleep(15);
    };
    await waitSim(holdSec);
    await page.evaluate(() => { __promo.setHold(false); });
  }
  const tRelease = await page.evaluate(() => __promo.simTime());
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
  return { mp4, dur: s1 - s0 };
}

rmSync(WORK, { recursive: true, force: true });
mkdirSync(WORK, { recursive: true });

const { browser, page } = await openViewer();
const clips = [];
const bannerPng = path.join(WORK, 'banner.png');

try {
  await renderOutroBanner(browser, bannerPng);

  // ---------------------------------------------------------------------------
  // SCENE 1 (hall): "THE HOURGLASS" — Minimalist steel funnel + golden sand & molten lava
  // pouring cleanly onto a sculpted glacial ice pyramid dead-center.
  // ---------------------------------------------------------------------------
  clips.push(await recordClip(page, '01-hourglass', 0, 6.2, async () => {
    await page.evaluate(() => {
      __promo.setBackdrop('hall');
      // Symmetrical minimalist architectural steel hourglass frame centered at x=0.50 (wide enough to frame JELLY cleanly!)
      __promo.beam('steel', 0.13, 0.86, 0.462, 0.44, 9);
      __promo.beam('steel', 0.87, 0.86, 0.538, 0.44, 9);
      // Lower wide framing wings forming a gallery pedestal
      __promo.beam('steel', 0.24, 0.04, 0.76, 0.04, 9);
      __promo.beam('steel', 0.24, 0.04, 0.20, 0.16, 9);
      __promo.beam('steel', 0.76, 0.04, 0.80, 0.16, 9);

      // Sculpted glacial ice pyramid resting cleanly on the pedestal directly under the waist
      __promo.triangle('ice', 0.36, 0.64, 0.055, 0.50, 0.34);

      // Sleek Inter Tight "JELLY" sitting cleanly inside the upper hourglass bulb with generous breathing room
      __promo.word('JELLY', ['sand', 'lava', 'sand', 'lava', 'sand'], 0.50, 0.78, 152, { tracking: 0.055 });
    });
  }));

  // ---------------------------------------------------------------------------
  // SCENE 2 (mountain): "THE STEPPED FOUNTAIN" — Symmetrical 3-tier minimalist concrete
  // zen cascade; "FLOW" in cobalt water & translucent amber honey overflows both lips!
  // ---------------------------------------------------------------------------
  clips.push(await recordClip(page, '02-fountain', 0.6, 6.2, async () => {
    await page.evaluate(() => {
      __promo.setBackdrop('mountain');
      // 3-tier perfectly symmetrical concrete fountain centered at x=0.50
      __promo.chalice('concrete', 0.50, 0.50, 0.13, 0.055, 0.024, 9);  // Tier 1 (top)
      __promo.chalice('concrete', 0.50, 0.29, 0.23, 0.060, 0.028, 9);  // Tier 2 (middle)
      __promo.chalice('concrete', 0.50, 0.06, 0.36, 0.090, 0.032, 10); // Tier 3 (wide mirror basin)

      // Subtle mirror water resting in the bottom basin already
      __promo.rect('water', 0.155, 0.072, 0.845, 0.115);

      // Crisp Inter Tight "FLOW" floating symmetrically above Tier 1 in cobalt water + golden honey
      __promo.word('FLOW', ['water', 'honey', 'water', 'honey'], 0.50, 0.76, 178, { tracking: 0.07 });
    });
  }));

  // ---------------------------------------------------------------------------
  // SCENE 3 (forest): "THE BALANCED ARCH" — Minimalist concrete colonnade over a quiet
  // blue water + amber oil reflecting pool; a sculpted steel sphere drops dead-center
  // to split the balanced timber lintel and tip "FALL" gracefully into the mirror basin.
  // ---------------------------------------------------------------------------
  clips.push(await recordClip(page, '03-arch', 0.6, 5.8, async () => {
    await page.evaluate(() => {
      __promo.setBackdrop('forest');
      // Wide low reflecting pool framed cleanly by slim concrete curbs
      __promo.rect('concrete', 0.10, 0.0, 0.114, 0.26, { hang: true });
      __promo.rect('concrete', 0.886, 0.0, 0.90, 0.26, { hang: true });
      __promo.rect('water', 0.118, 0.01, 0.882, 0.165);
      __promo.rect('oil', 0.118, 0.172, 0.882, 0.225);

      // Two slender architectural concrete piers rising symmetrically out of the water
      __promo.rect('concrete', 0.25, 0.01, 0.268, 0.52, { hang: true });
      __promo.rect('concrete', 0.732, 0.01, 0.75, 0.52, { hang: true });

      // 3-piece balanced rigid timber lintel with clean clearance so it splits smoothly without pinching
      __promo.rect('wood', 0.22, 0.525, 0.415, 0.556, { hang: false });
      __promo.rect('wood', 0.432, 0.525, 0.568, 0.556, { hang: false });
      __promo.rect('wood', 0.585, 0.525, 0.78, 0.556, { hang: false });

      // Crisp Inter Tight rigid letters "FALL" balanced right atop the timber lintel
      __promo.word('FALL', ['wood', 'steel', 'steel', 'wood'], 0.50, 0.662, 136, { hang: false, tracking: 0.085 });

      // Single heavy sculpted steel sphere poised directly above the centre axis!
      __promo.circle('steel', 0.50, 0.88, 28, { hang: false });
    });
  }));

  // ---------------------------------------------------------------------------
  // SCENE 4 (hall): "THE TWIN CHALICE — PHYSICS" — Symmetrical architectural vessel holding
  // serene cobalt water (left) and glowing molten lava (right) split by a slender ice spire;
  // rigid Inter Tight "PHYSICS" drops in unison to launch twin colliding waves & rising steam.
  // ---------------------------------------------------------------------------
  clips.push(await recordClip(page, '04-physics', 0.6, 6.2, async () => {
    await page.evaluate(() => {
      __promo.setBackdrop('hall');
      // Symmetrical gallery vessel framing the lower third
      __promo.beam('concrete', 0.10, 0.03, 0.90, 0.03, 10);
      __promo.beam('concrete', 0.10, 0.03, 0.06, 0.34, 10);
      __promo.beam('concrete', 0.90, 0.03, 0.94, 0.34, 10);

      // Slender sculpted ice obelisk dead-center separating cobalt water & glowing molten lava
      __promo.triangle('ice', 0.484, 0.516, 0.045, 0.50, 0.38);
      __promo.rect('water', 0.095, 0.045, 0.480, 0.265);
      __promo.rect('lava', 0.520, 0.045, 0.905, 0.265);

      // Crisp Inter Tight "PHYSICS" suspended cleanly in upper negative space
      __promo.word('PHYSICS', ['steel', 'concrete', 'wood', 'steel', 'wood', 'concrete', 'steel'], 0.50, 0.68, 174, { hang: false, tracking: 0.05 });
    });
  }));
} finally {
  await browser.close();
}

// Assemble with smooth 0.35s crossfades between scenes + sleek Inter Tight/Inter outro bar in final 3.6s
console.log('\n=== Assembling final architectural X promo MP4 (with smooth crossfades) ===');
const XFADE = 0.35;
const durs = clips.map((c) => {
  const s = execFileSync('/opt/homebrew/bin/ffprobe', [
    '-v', 'error', '-show_entries', 'format=duration', '-of', 'default=noprint_wrappers=1:nokey=1', c.mp4,
  ]).toString().trim();
  return parseFloat(s);
});

const o1 = durs[0] - XFADE;
const o2 = o1 + durs[1] - XFADE;
const o3 = o2 + durs[2] - XFADE;
const totalDur = o3 + durs[3];
console.log(`Clip durations: ${durs.map((d) => d.toFixed(2)).join('s, ')}s -> total ${totalDur.toFixed(2)}s`);

const tShow = Math.max(0, totalDur - 3.6).toFixed(2);
const filterComplex = [
  `[0:v][1:v]xfade=transition=fade:duration=${XFADE}:offset=${o1.toFixed(3)}[v01]`,
  `[v01][2:v]xfade=transition=fade:duration=${XFADE}:offset=${o2.toFixed(3)}[v02]`,
  `[v02][3:v]xfade=transition=fade:duration=${XFADE}:offset=${o3.toFixed(3)}[v03]`,
  `[v03][4:v]overlay=0:0:enable='gte(t,${tShow})':shortest=1,fade=t=out:st=${(totalDur - 0.45).toFixed(2)}:d=0.45,scale=in_range=full:out_range=tv,format=yuv420p[v]`,
].join(';');

execFileSync('/opt/homebrew/bin/ffmpeg', [
  '-y', '-loglevel', 'error',
  '-i', clips[0].mp4,
  '-i', clips[1].mp4,
  '-i', clips[2].mp4,
  '-i', clips[3].mp4,
  '-loop', '1', '-i', bannerPng,
  '-filter_complex', filterComplex,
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
