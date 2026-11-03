// Driver and recorder for the Jelly Physics viewer. Hides the page chrome, fills 1600x900 with the sim canvas,
// records CDP screencast frames with their timestamps and lets film.mjs script the pointer in canvas fractions.
import { chromium } from '/Users/robin/Projects/node_modules/playwright/index.mjs';
import { writeFileSync, mkdirSync, rmSync } from 'node:fs';
import { execFileSync } from 'node:child_process';
export const W = Number(process.env.JELLY_W ?? 1600), H = Number(process.env.JELLY_H ?? 900);
// The window fit() sees (see open): 1700x1000 makes it pick 4 screen pixels a world pixel for the 1600x900 film.
const [FW, FH] = (process.env.JELLY_WIN ?? '1700x1000').split('x').map(Number);
export const URL = process.env.JELLY_URL ?? 'https://pixel-game-4.projects.localhost/';
const CSS = `
body > canvas,body > span,header,#tools,.pane .label,#branch-notes,#note{display:none!important}
body{margin:0!important;background:#121316;overflow:hidden}
#stage{display:block!important}
#panes{position:fixed;inset:0}
.pane{margin:0!important}
.pane .view{width:${W}px;height:${H}px}
.pane canvas{width:${W}px!important;height:${H}px!important;border:0!important;position:absolute;left:0;top:0}
.pane canvas.over{left:0!important;top:0!important;${process.env.SHOW_OVER ? '' : 'display:none'}}
`;
export async function open({ record } = {}) {
  const browser = await chromium.launch({ channel: 'chromium', args: ['--ignore-certificate-errors', '--enable-unsafe-webgpu', '--enable-gpu', '--ignore-gpu-blocklist', '--use-angle=metal'] });
  const page = await browser.newPage({ viewport: { width: W, height: H }, ignoreHTTPSErrors: true });
  page.on('pageerror', (e) => console.log('pageerror', e.message));
  await page.addStyleTag({ content: '' }).catch(() => {});
  // fit() picks whole-pixel scales from the window size; claim a larger window so it picks 4 (the canvas is forced to 1600x900, 3.92 per world pixel), keeping draw/erase aim true.
  await page.addInitScript(([fw, fh]) => { Object.defineProperty(window, 'innerWidth', { get: () => fw }); Object.defineProperty(window, 'innerHeight', { get: () => fh }); }, [FW, FH]);
  await page.goto(URL);
  await page.addStyleTag({ content: CSS });
  await page.waitForFunction(() => !document.getElementById('status').textContent.startsWith('loading') && document.querySelector('.pane canvas'), null, { timeout: 30000 });
  await page.evaluate(() => { for (const c of document.querySelectorAll('body > canvas, body > span')) c.style.display = 'none'; dispatchEvent(new Event('resize')); });
  await page.waitForTimeout(1500);
  const api = { browser, page, frames: [], samples: [], t0: 0, base: 0, last: 0 };
  // Sim time, continuous across restarts, read from the pane label ("t 12.34 s").
  api.sim = async () => {
    const txt = await page.evaluate(() => document.querySelector('.pane .label')?.textContent ?? '').catch(() => '');
    const m = /t ([\d.]+) s/.exec(txt);
    if (m) { const v = +m[1]; if (v < api.last - 0.5) api.base += api.last; api.last = v; }
    return api.base + api.last;
  };
  // The choreography and the frames both run on sim time, so a loaded machine slows the film's making, not its motion.
  api.sampler = setInterval(async () => { const w = Date.now() / 1000; const v = await api.sim(); api.samples.push([w, v]); }, 20);
  // The viewer's runaway guard pauses the run; resume it and log when it happens.
  api.guard = setInterval(async () => {
    const s = await page.evaluate(() => document.getElementById('status').textContent).catch(() => '');
    if (s.includes('paused:')) { console.log('GUARD', s); await page.evaluate(() => document.getElementById('pause').click()).catch(() => {}); }
  }, 30);
  if (record) {
    const cdp = await page.context().newCDPSession(page);
    cdp.on('Page.screencastFrame', ({ data, metadata, sessionId }) => {
      api.frames.push({ t: metadata.timestamp, data });
      cdp.send('Page.screencastFrameAck', { sessionId }).catch(() => {});
    });
    await cdp.send('Page.startScreencast', { format: 'jpeg', quality: 90, maxWidth: W, maxHeight: H, everyNthFrame: 1 });
    api.cdp = cdp;
  }
  return api;
}
export const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
export async function finish(api, out, fps = 30) {
  clearInterval(api.guard); clearInterval(api.sampler); await api.cdp.send('Page.stopScreencast');
  const dir = new globalThis.URL('./frames', import.meta.url).pathname; rmSync(dir, { recursive: true, force: true }); mkdirSync(dir, { recursive: true });
  const f = api.frames, S = api.samples.filter((p, i, a) => i === 0 || p[1] >= a[i - 1][1]);
  const simAt = (w) => { // interpolate sim time at wall time w
    let lo = 0, hi = S.length - 1;
    if (w <= S[0][0]) return S[0][1]; if (w >= S[hi][0]) return S[hi][1];
    while (hi - lo > 1) { const m = (lo + hi) >> 1; if (S[m][0] <= w) lo = m; else hi = m; }
    const k = (w - S[lo][0]) / (S[hi][0] - S[lo][0] || 1); return S[lo][1] + k * (S[hi][1] - S[lo][1]);
  };
  const ft = f.map((fr) => simAt(fr.t));
  f.forEach((fr, i) => writeFileSync(`${dir}/${i}.jpg`, Buffer.from(fr.data, 'base64')));
  const s0 = ft[0], s1 = ft.at(-1); let txt = '', j = 0, n = 0;
  for (let k = 0; s0 + k / fps <= s1; k++) { const sk = s0 + k / fps; while (j + 1 < f.length && ft[j + 1] <= sk) j++; txt += `file '${dir}/${j}.jpg'\nduration ${(1 / fps).toFixed(5)}\n`; n++; }
  txt += `file '${dir}/${j}.jpg'\n`;
  writeFileSync(`${dir}/list.txt`, txt);
  const wall = f.at(-1).t - f[0].t;
  console.log(`${f.length} frames captured over ${wall.toFixed(1)}s wall = ${(f.length / wall).toFixed(1)} fps; sim time ${(s1 - s0).toFixed(1)}s; ${n} output frames at ${fps} fps; distinct ${new Set(txt.match(/\d+\.jpg/g)).size}`);
  execFileSync('/opt/homebrew/bin/ffmpeg', ['-y', '-loglevel', 'error', '-f', 'concat', '-safe', '0', '-i', `${dir}/list.txt`, '-vf', `fps=${fps},scale=out_range=tv:flags=bicubic,format=yuv420p`, '-pix_fmt', 'yuv420p', '-c:v', 'libx264', '-preset', 'slow', '-crf', '15', '-movflags', '+faststart', out], { stdio: 'inherit' });
}
// Pointer helpers, positions as fractions of the canvas.
export function tools(api) {
  const { page } = api;
  const px = (x, y) => [x * W, y * H];
  const t = {
    mode: (m) => page.evaluate((m) => document.getElementById('m-' + m).click(), m),
    mat: (n) => page.evaluate((n) => { [...document.querySelectorAll('#palette button')].find((b) => b.textContent === n)?.click(); }, n),
    brush: (v) => page.evaluate((v) => { const s = document.getElementById('brush'); s.value = String(v); s.dispatchEvent(new Event('change')); }, v),
    inplace: (on) => page.evaluate((on) => { document.getElementById('inplace').checked = on; }, on),
    key: (k, n = 1) => (async () => { for (let i = 0; i < n; i++) await page.keyboard.press(k); })(),
    aim: async (steps) => { // from current aim: +right(d)/-left(a)
      for (let i = 0; i < Math.abs(steps); i++) await page.keyboard.press(steps > 0 ? 'd' : 'a');
    },
    move: (x, y) => page.mouse.move(...px(x, y)),
    down: () => page.mouse.down(), up: () => page.mouse.up(),
    // Drag through waypoints [[x,y],...] over `sec` seconds in real time; ease optional.
    path: async (pts, sec, { hold = true, shift = false, alt = false, ease = (u) => u } = {}) => {
      await page.mouse.move(...px(...pts[0]));
      if (shift) await page.keyboard.down('Shift');
      if (alt) await page.keyboard.down('Alt');
      if (hold) await page.mouse.down();
      const t0 = await api.sim(), seg = pts.length - 1;
      for (;;) {
        const u = Math.min(1, ((await api.sim()) - t0) / sec);
        const s = ease(u) * seg, i = Math.min(seg - 1, Math.floor(s)), f = s - i;
        const x = pts[i][0] + (pts[i + 1][0] - pts[i][0]) * f, y = pts[i][1] + (pts[i + 1][1] - pts[i][1]) * f;
        await page.mouse.move(...px(x, y));
        if (u >= 1) break;
      }
      if (hold) await page.mouse.up();
      if (shift) await page.keyboard.up('Shift');
      if (alt) await page.keyboard.up('Alt');
    },
    wait: async (sec) => { const t0 = await api.sim(); while ((await api.sim()) - t0 < sec) await sleep(10); },
    status: () => page.evaluate(() => document.getElementById('status').textContent),
  };
  return t;
}
