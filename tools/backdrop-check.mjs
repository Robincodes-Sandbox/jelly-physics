// The sandbox viewer's backdrop (pixel-game-4#50, public/viewer/backdrop.js) in headless Chromium on Metal.
// node tools/backdrop-check.mjs [base-url] [--look-only]
// 1. The picture: a scene painted while paused, read back from the engine's canvas with the backdrop on and with
//    ?backdrop=0. Off, every pixel opaque; on, every pixel the old air drew is clear and every other pixel is the
//    same colour, opaque. 2. The CPU path (?gpu=0) and reduced motion: no backdrop, or no motion. 3. The parallax
//    series: a scripted pointer path over the view, the eased offset per animation frame, judged for jumps and
//    overshoot, and back to rest. 4. Frame intervals during a pour with and without. 5. Stills at 1920 x 1080 with
//    sand, water and lava poured, to target/backdrop/. Non-zero on any WRONG.
import { createRequire } from 'node:module';
import { mkdirSync, writeFileSync } from 'node:fs';
const require = createRequire('/Users/robin/Projects/node_modules/');
const { chromium } = require('playwright');

const args = process.argv.slice(2);
const lookOnly = args.includes('--look-only');
const base = (args.find((a) => !a.startsWith('--')) ?? 'https://pixel-game-4-backdrop.projects.localhost/').replace(/\/?$/, '/');
const out = 'target/backdrop';
mkdirSync(out, { recursive: true });
const AIR = [0x14, 0x15, 0x18];
let ok = true;
const fail = (why) => { console.log(`WRONG  ${why}`); ok = false; };
setTimeout(() => { console.log('WRONG  deadline'); process.exit(1); }, 300000).unref();

const browser = await chromium.launch({
  channel: 'chromium',
  args: ['--ignore-certificate-errors', '--enable-unsafe-webgpu', '--enable-gpu', '--ignore-gpu-blocklist', '--use-angle=metal'],
});

async function open(query, { w = 1920, h = 1080, reduced = false, prefsBackdrop = null } = {}) {
  const page = await browser.newPage({ viewport: { width: w, height: h }, ignoreHTTPSErrors: true });
  if (prefsBackdrop) await page.addInitScript((name) => { if (!sessionStorage.getItem('backdrop-seeded')) { localStorage.setItem('jp.prefs', JSON.stringify({ v: 1, backdrop: name })); sessionStorage.setItem('backdrop-seeded', '1'); } }, prefsBackdrop);
  if (reduced) await page.emulateMedia({ reducedMotion: 'reduce' });
  page.on('pageerror', (e) => fail(`page error ${e.message}`));
  await page.goto(`${base}${query}`);
  await page.locator('.pane canvas:not(.over)').waitFor({ timeout: 15000 });
  await page.waitForFunction(() => !document.getElementById('status').textContent.startsWith('loading') && globalThis.jpDebug?.view(), null, { timeout: 30000 }).catch(() => {});
  await page.waitForTimeout(500);
  return page;
}
const engine = (page) => page.locator('.pane canvas:not(.over)');

// Choices are exercised through the actual dropdown. URL overrides are temporary;
// weather must stop when reduced motion is enabled on a page already running.
async function choices() {
  const page = await open('?backdrop=hall', { w: 1400, h: 900, prefsBackdrop: 'forest' });
  const initial = await page.evaluate(() => ({ name: jpBackdrop.name, saved: JSON.parse(localStorage.getItem('jp.prefs')).backdrop }));
  console.log(`choice   explicit hall over saved forest: ${initial.name}, stored ${initial.saved}`);
  if (initial.name !== 'hall' || initial.saved !== 'forest') fail('URL choice did not override temporarily');
  const picture = () => page.evaluate(async () => {
    const b = await import(new URL('viewer/backdrop.js', location.href).href);
    const c = document.createElement('canvas'); c.width = 204; c.height = 112;
    b.under(c.getContext('2d'), c.width, c.height);
    return c.toDataURL();
  });
  for (const name of ['mountain', 'forest', 'lodge', 'lodgeiso', 'purplesea', 'hall']) {
    await page.click('#bkd .drop-btn');
    await page.click(`#bkd [data-value="${name}"]`);
    await page.waitForTimeout(400);
    const state = await page.evaluate(() => ({ name: jpBackdrop.name, saved: JSON.parse(localStorage.getItem('jp.prefs')).backdrop, n: document.querySelectorAll('.pane canvas:not(.over)').length }));
    if (state.name !== name || state.saved !== name || state.n !== 1) fail(`picker ${name}: ${JSON.stringify(state)}`);
    await page.emulateMedia({ reducedMotion: 'reduce' });
    await page.waitForTimeout(200);
    await page.evaluate(() => { jpBackdrop.series.length = 0; });
    const a = await picture();
    await page.mouse.move(900, 400);
    await page.waitForTimeout(650);
    const b = await picture(), frames = await page.evaluate(() => jpBackdrop.series.length);
    console.log(`choice   ${name}: stored ${state.saved}, one engine canvas ${state.n}, reduced-motion frames ${frames}, still ${a === b}`);
    if (a !== b || frames) fail(`${name}: weather/parallax moved after reduced-motion change`);
    await page.emulateMedia({ reducedMotion: 'no-preference' });
    await page.waitForTimeout(400);
    if (!(await page.evaluate(() => jpBackdrop.series.length))) fail(`${name}: motion did not resume`);
  }
  await page.reload();
  await page.waitForFunction(() => globalThis.jpBackdrop?.on);
  if ((await page.evaluate(() => jpBackdrop.name)) !== 'hall') fail('chosen backdrop did not survive reload');
  await page.close();
}

// The engine's canvas read back in the frame it was drawn.
const readback = (page) => page.evaluate(() => new Promise((done) => requestAnimationFrame(() => {
  const v = document.querySelector('.pane canvas:not(.over)');
  const g = new OffscreenCanvas(v.width, v.height).getContext('2d');
  g.drawImage(v, 0, 0);
  done({ w: v.width, h: v.height, px: Array.from(g.getImageData(0, 0, v.width, v.height).data) });
})));

// Pours `name` with the hose from (fx, fy) of the canvas for `s` seconds.
async function pour(page, name, fx, fy, s) {
  const box = await engine(page).boundingBox();
  await page.locator('#palette button', { hasText: new RegExp(`^${name}$`) }).click();
  await page.mouse.move(box.x + box.width * fx, box.y + box.height * fy);
  await page.mouse.down();
  await page.waitForTimeout(s * 1000);
  await page.mouse.up();
}

async function scene(page) {
  await pour(page, 'sand', 0.3, 0.2, 3);
  await pour(page, 'water', 0.62, 0.2, 3);
  await pour(page, 'lava', 0.82, 0.25, 1.6);
  await pour(page, 'sand', 0.12, 0.3, 1.2);
  await page.waitForTimeout(1500);
}

await choices();

if (!lookOnly) {
  // 1. The picture, paused and painted the same on both.
  const paint = async (page) => {
    await page.click('#pause');
    await page.evaluate(() => {
      const v = globalThis.jpDebug.view();
      const id = Object.fromEntries(JSON.parse(v.materials()).map((m) => [m.name, m.id]));
      v.reset();
      v.paint(id.water, 44, 4, 164, 40); v.paint(id.sand, 184, 4, 264, 64); v.paint(id.lava, 284, 4, 364, 30);
      v.paint(id.water, 104, 120, 144, 140); v.paint(id.gravel, 300, 150, 330, 170);
    });
    await page.waitForTimeout(600);
    return readback(page);
  };
  const offPage = await open('?backdrop=0', { w: 1400, h: 900 });
  const off = await paint(offPage);
  await offPage.close();
  const onPage = await open('', { w: 1400, h: 900 });
  const on = await paint(onPage);
  const bOn = await onPage.evaluate(() => globalThis.jpBackdrop.on);
  await onPage.close();
  if (off.w !== on.w || off.h !== on.h) fail(`canvas sizes differ: ${off.w}x${off.h} and ${on.w}x${on.h}`);
  let offOpaque = 0, air = 0, airClear = 0, matter = 0, matterSame = 0, partial = 0;
  for (let i = 0; i < off.px.length; i += 4) {
    if (off.px[i + 3] === 255) offOpaque++;
    const isAir = off.px[i] === AIR[0] && off.px[i + 1] === AIR[1] && off.px[i + 2] === AIR[2];
    if (on.px[i + 3] > 0 && on.px[i + 3] < 255) partial++;
    if (isAir) { air++; if (on.px[i + 3] === 0) airClear++; } else {
      matter++;
      if (on.px[i + 3] === 255 && on.px[i] === off.px[i] && on.px[i + 1] === off.px[i + 1] && on.px[i + 2] === off.px[i + 2]) matterSame++;
    }
  }
  const n = off.px.length / 4, pc = (a, b) => `${((100 * a) / Math.max(1, b)).toFixed(3)}%`;
  console.log(`picture  ${on.w}x${on.h}  backdrop on ${bOn}  off: opaque ${pc(offOpaque, n)}  on: air clear ${pc(airClear, air)} of ${air}  matter same and opaque ${pc(matterSame, matter)} of ${matter}  partial ${partial}`);
  if (!bOn) fail('the backdrop did not come on');
  if (offOpaque !== n) fail('?backdrop=0 drew see-through pixels');
  if (airClear !== air) fail(`${air - airClear} air pixels not clear`);
  if (matterSame !== matter) fail(`${matter - matterSame} matter pixels changed`);

  // A rec still (session.js) draws the backdrop under the clear air: opaque, and not the old air where it is air.
  const sp = await open('', { w: 1400, h: 900 });
  const still0 = await sp.evaluate(async () => {
    const b = await import(new URL('viewer/backdrop.js', location.href).href), v = document.querySelector('.pane canvas:not(.over)');
    const c = new OffscreenCanvas(640, Math.round((640 * v.height) / v.width)), g = c.getContext('2d');
    b.under(g, c.width, c.height); g.drawImage(v, 0, 0, c.width, c.height);
    const d = g.getImageData(0, 0, c.width, c.height).data;
    let clear = 0, air = 0;
    for (let i = 0; i < d.length; i += 4) { if (d[i + 3] < 255) clear++; if (d[i] === 0x14 && d[i + 1] === 0x15 && d[i + 2] === 0x18) air++; }
    return { clear, air, n: d.length / 4 };
  });
  await sp.close();
  console.log(`still    rec still: ${still0.clear} of ${still0.n} pixels not opaque, ${still0.air} the old air`);
  if (still0.clear) fail('a rec still has see-through pixels');

  // 2. The CPU path and reduced motion.
  const cpu = await open('?gpu=0', { w: 1400, h: 900 });
  const c = await cpu.evaluate(() => ({ on: globalThis.jpBackdrop.on, els: document.querySelectorAll('.backdrop').length, status: document.getElementById('status').textContent.slice(0, 40) }));
  console.log(`cpu      backdrop ${c.on} elements ${c.els}  ${c.status}`);
  if (c.on || c.els) fail('a backdrop on the CPU path');
  await cpu.close();
  const still = await open('', { w: 1400, h: 900, reduced: true });
  const box0 = await engine(still).boundingBox();
  for (let i = 0; i <= 20; i++) { await still.mouse.move(box0.x + box0.width * (i / 20), box0.y + box0.height * 0.3); await still.waitForTimeout(16); }
  await still.waitForTimeout(300);
  const r = await still.evaluate(() => ({ on: globalThis.jpBackdrop.on, frames: globalThis.jpBackdrop.series.length, t: [...document.querySelectorAll('.backdrop > div')].map((e) => e.style.transform) }));
  console.log(`reduced  backdrop ${r.on} frames moved ${r.frames}  transforms ${r.t.join(' | ')}`);
  if (!r.on || r.frames > 1) fail('reduced motion moved the backdrop');
  await still.close();

  // 3. The parallax series: across, back, a circle, then to the view's centre and rest; then out of the window.
  const page = await open('', { w: 1400, h: 900 });
  const box = await engine(page).boundingBox();
  const at = (fx, fy) => page.mouse.move(box.x + box.width * fx, box.y + box.height * fy);
  await page.evaluate(() => { globalThis.jpBackdrop.series.length = 0; });
  const path = [];
  for (let i = 0; i <= 60; i++) path.push([0.05 + 0.9 * (i / 60), 0.5]);
  for (let i = 0; i <= 30; i++) path.push([0.95 - 0.9 * (i / 30), 0.5 - 0.4 * (i / 30)]);
  for (let i = 0; i <= 90; i++) path.push([0.5 + 0.35 * Math.cos((i / 90) * 2 * Math.PI), 0.5 + 0.35 * Math.sin((i / 90) * 2 * Math.PI)]);
  path.push([0.98, 0.98], [0.02, 0.02]);
  for (const [fx, fy] of path) { await at(fx, fy); await page.waitForTimeout(16); }
  await at(0.5, 0.5);
  await page.waitForTimeout(3000);
  const s1 = await page.evaluate(() => globalThis.jpBackdrop.series.slice());
  await page.mouse.move(box.x + box.width, box.y + box.height * 0.5);
  await page.evaluate(() => dispatchEvent(new PointerEvent('pointerout', { relatedTarget: null })));
  await page.waitForTimeout(400);
  const left = await page.evaluate(() => [globalThis.jpBackdrop.target.x, globalThis.jpBackdrop.target.y]);
  await page.close();
  const near = s1.map((r) => r[5][r[5].length - 1]);
  const ts = s1.map((r) => r[0]);
  // The near layer's offset is in screen px with the drift excluded (near does not drift): its frame-to-frame step
  // and the change of that step.
  let step = 0, accel = 0, over = 0, cost = 0, costMax = 0, gaps = 0;
  for (let i = 1; i < s1.length; i++) {
    const d = Math.abs(near[i] - near[i - 1]);
    step = Math.max(step, d);
    if (i > 1) accel = Math.max(accel, Math.abs(near[i] - 2 * near[i - 1] + near[i - 2]));
    // Overshoot: the eased position past its target on the far side of where it came from.
    const [, tx, , px] = s1[i], [, , , ppx] = s1[i - 1];
    if ((px - tx) * (ppx - tx) < -1e-6) over++;
    if (ts[i] - ts[i - 1] > 40) gaps++;
  }
  for (const r of s1) { cost += r[6]; costMax = Math.max(costMax, r[6]); }
  const last = s1[s1.length - 1];
  const csv = ['ms,target_x,target_y,pos_x,pos_y,' + s1[0][5].map((_, i) => `layer${i}_px`).join(',') + ',tick_ms', ...s1.map((r) => [r[0], r[1], r[2], r[3], r[4], ...r[5], r[6]].join(','))];
  writeFileSync(`${out}/parallax.csv`, csv.join('\n'));
  console.log(`parallax ${s1.length} frames over ${((ts[ts.length - 1] - ts[0]) / 1000).toFixed(1)} s  near layer: max step ${step.toFixed(2)} px a frame, max change of step ${accel.toFixed(2)} px  overshoots ${over}  gaps over 40 ms ${gaps}  rest ${last[3].toFixed(4)},${last[4].toFixed(4)}  tick mean ${(cost / s1.length).toFixed(3)} ms max ${costMax.toFixed(3)} ms  after leaving: target ${left}`);
  if (over) fail(`the offset overshot its target ${over} times`);
  if (step > 3) fail(`a jump of ${step.toFixed(2)} px in a frame`);
  if (Math.abs(last[3]) > 0.002 || Math.abs(last[4]) > 0.002) fail('did not come back to rest');
  if (left[0] !== 0 || left[1] !== 0) fail('leaving the window did not set the rest');

  // 4. Frame intervals during the same pours, on and off.
  for (const q of ['', '?backdrop=0']) {
    const p = await open(q, { w: 1920, h: 1080 });
    await p.evaluate(() => {
      globalThis.gaps = [];
      let last = performance.now();
      const f = (t) => { globalThis.gaps.push(t - last); last = t; requestAnimationFrame(f); };
      requestAnimationFrame(f);
    });
    await scene(p);
    const g = (await p.evaluate(() => globalThis.gaps)).slice(30).sort((a, b) => a - b);
    const st = await p.evaluate(() => document.getElementById('status').textContent);
    const mean = g.reduce((a, b) => a + b, 0) / g.length;
    console.log(`frames   ${(q || 'backdrop on').padEnd(12)} ${g.length} frames  mean ${mean.toFixed(2)} ms  p50 ${g[g.length >> 1].toFixed(2)}  p95 ${g[Math.floor(g.length * 0.95)].toFixed(2)}  p99 ${g[Math.floor(g.length * 0.99)].toFixed(2)}  status: ${st.replace(/.*sim\/real/, 'sim/real')}`);
    await p.close();
  }
}

// 5. Stills.
for (const [q, name] of [['', 'final-1920'], ['?backdrop=0', 'plain-1920']]) {
  const p = await open(q, { w: 1920, h: 1080 });
  await scene(p);
  await p.mouse.move(1500, 300);
  await p.waitForTimeout(1200);
  await p.screenshot({ path: `${out}/${name}.png` });
  await engine(p).screenshot({ path: `${out}/${name}-view.png` });
  console.log(`still    ${out}/${name}.png`);
  await p.close();
}
await browser.close();
console.log(ok ? 'ok' : 'WRONG');
process.exit(ok ? 0 : 1);
