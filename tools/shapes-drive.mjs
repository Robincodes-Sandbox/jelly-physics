// Drives the shape tools (pixel-game-4#245, ADR 0106) in headless Chromium on Metal and records what each made, from
// the panel's own report (the plan's particles, pixels and kg), the page's particle count before and after, and the
// panel's words: a dense sand circle dropped, a snow rectangle hung and then cut, a water polygon (hang refused), a
// gravel star from the default SVG path, a hot-cored sand circle with its phase words, snow at 20 C (melts), a
// concrete rectangle dropped (one body) and hung (ground), Escape and Enter on a polygon, and the pen as before.
// Each step prints one line and a JSON record; non-zero when a step does not do what it says or the page throws.
// node tools/shapes-drive.mjs [url] [out.json]
import { createRequire } from 'node:module';
import { writeFileSync } from 'node:fs';
const require = createRequire('/Users/robin/Projects/node_modules/');
const { chromium } = require('playwright');

const url = process.argv[2] ?? 'https://pixel-game-4.projects.localhost/b/shapes/';
const out = process.argv[3] ?? '';
const browser = await chromium.launch({
  channel: 'chromium',
  args: ['--ignore-certificate-errors', '--enable-unsafe-webgpu', '--enable-gpu', '--ignore-gpu-blocklist', '--use-angle=metal'],
});
const page = await browser.newPage({ viewport: { width: 1400, height: 900 }, ignoreHTTPSErrors: true });
const errors = [];
page.on('console', (m) => { if (m.type() === 'error') errors.push(m.text().split('\n')[0]); });
page.on('pageerror', (e) => errors.push(`pageerror ${e.message}`));
const steps = [];
let ok = true;
const wait = (ms) => page.waitForTimeout(ms);
const particles = async () => Number(((await page.textContent('#label')) ?? '').match(/(\d+) particles/)?.[1] ?? NaN);
// The most particles the label shows over `ms`, read every 50 ms: water from a shape soaks into sand and snow it reaches
// (pore water, mass exact, pixel-game-4#286), taking particles away after they are made, so the peak is what was made.
const peak = async (ms) => { let n = -Infinity; for (let t = 0; t < ms; t += 50) { n = Math.max(n, await particles()); await wait(50); } return n; };
const text = (id) => page.evaluate((i) => document.getElementById(i)?.textContent ?? '', id);
const last = () => page.evaluate(() => globalThis.jpShapes.at(-1) ?? null);
const material = (name) => page.locator('#palette button', { hasText: new RegExp(`^${name}$`) }).click();
const kind = (k) => page.click(`#shape-set .kinds button[data-kind="${k}"]`);
// A panel slider to the step whose words read `say`.
const set = (id, say) => page.evaluate(([i, s]) => {
  const el = document.getElementById(i);
  for (let k = 0; k <= Number(el.max); k++) {
    el.value = k;
    el.dispatchEvent(new Event('input'));
    if (document.getElementById(`${i}-v`).textContent === s) return true;
  }
  return false;
}, [id, say]);
const record = (name, pass, facts) => {
  steps.push({ name, pass, ...facts });
  console.log(`${pass ? 'ok  ' : 'FAIL'} ${name}: ${JSON.stringify(facts)}`);
  if (!pass) ok = false;
};

try {
  await page.goto(url);
  await page.waitForSelector('.pane canvas:not(.over)', { timeout: 15000 });
  await page.waitForFunction(() => !document.getElementById('status').textContent.startsWith('loading'), null, { timeout: 30000 });
  await page.evaluate(() => { globalThis.jpShapes = []; });
  const box = await page.locator('.pane canvas:not(.over)').boundingBox();
  const P = (fx, fy) => [box.x + box.width * fx, box.y + box.height * fy];
  // In the full-window view the tools and materials windows float over the left of the view: a drag with a corner
  // under one moves right, a fiftieth of the view at a time, until all four corners are on the view.
  const onView = ([x, y]) => page.evaluate(([px, py]) => document.elementFromPoint(px, py)?.matches('.pane canvas') ?? false, [x, y]);
  const drag = async ([ax, ay], [bx, by]) => {
    for (let n = 0; n < 25; n++) {
      const corners = await Promise.all([[ax, ay], [bx, by], [ax, by], [bx, ay]].map(onView));
      if (corners.every(Boolean)) break;
      ax += box.width * 0.02; bx += box.width * 0.02;
    }
    await page.mouse.move(ax, ay); await page.mouse.down(); await page.mouse.move(bx, by, { steps: 6 }); await page.mouse.up();
  };
  const click = async ([x, y]) => { await page.mouse.click(x, y); await wait(60); };
  await page.keyboard.press('KeyB');
  await wait(200);
  record('panel shows in draw mode', !(await page.isHidden('#shape-set')), { kinds: await page.$$eval('#shape-set .kinds button', (b) => b.map((x) => x.dataset.kind)) });

  // 1. A dense sand circle, dropped.
  await kind('circle');
  await material('sand');
  await set('shape-pc', '100 %');
  let before = await particles();
  await drag(P(0.2, 0.25), P(0.24, 0.25));
  await wait(300);
  let r = await last();
  await wait(1500);
  let after = await particles();
  record('circle: dense sand dropped', r?.report.made === 'grains' && r.report.particles > r.report.pixels && after - before === r.report.particles,
    { report: r?.report, pack: await text('shape-pack-why'), before, after, line: await text('shape-report') });

  // 2. A snow rectangle hung: no particles while held; erasing through its bottom row lets the rest fall.
  await kind('rect');
  await material('snow');
  await set('shape-pc', '50 %');
  await page.click('#shape-hang');
  before = await particles();
  await drag(P(0.4, 0.15), P(0.47, 0.3));
  await wait(1000);
  r = await last();
  after = await particles();
  record('rect: snow hung', r?.report.made === 'held' && after === before, { report: r?.report, place: await text('shape-place'), before, after });
  await page.keyboard.press('KeyE');
  await drag(P(0.39, 0.29), P(0.48, 0.29));
  await wait(1500);
  const cut = await particles();
  record('rect: the cut releases the hung snow', cut > after, { before: after, after: cut });
  await page.keyboard.press('KeyB');
  await page.click('#shape-drop');

  // 3. A water polygon: hang refused; three points and the first again close it.
  await kind('polygon');
  await material('water');
  const hangOff = await page.isDisabled('#shape-hang');
  const why = await page.getAttribute('#shape-hang', 'title');
  before = await particles();
  for (const p of [P(0.6, 0.2), P(0.7, 0.2), P(0.65, 0.32), P(0.6, 0.2)]) await click(p);
  after = await peak(1100);
  r = await last();
  record('polygon: water, closed on its first point', r?.report.made === 'grains' && hangOff && after - before === r.report.particles, { hangOff, why, report: r?.report, before, after });

  // 4. Escape drops a polygon in hand; Enter closes one.
  const n0 = await page.evaluate(() => globalThis.jpShapes.length);
  for (const p of [P(0.6, 0.45), P(0.7, 0.45)]) await click(p);
  await page.keyboard.press('Escape');
  for (const p of [P(0.6, 0.45), P(0.7, 0.45), P(0.65, 0.55)]) await click(p);
  await page.keyboard.press('Enter');
  await wait(300);
  const n1 = await page.evaluate(() => globalThis.jpShapes.length);
  record('polygon: Escape drops it, Enter closes it', n1 - n0 === 1, { made: n1 - n0 });

  // 5. The default SVG path (a star) in gravel at 64 px; the mask is cut to the filled pixels, so a side may come a
  // pixel or two under.
  await kind('svg');
  await material('gravel');
  await page.evaluate(() => { const el = document.getElementById('shape-size'); el.value = 5; el.dispatchEvent(new Event('input')); });
  await page.mouse.move(...P(0.85, 0.2));
  await wait(100);
  const size = await text('shape-svg-why');
  // The earlier steps' water may still be soaking into their sand (pore water, mass exact, pixel-game-4#286), which
  // takes particles away while the star lands. The same 1.1 s idle just before measures that drift: zero on a world
  // without soaking, so the count stays exact there.
  // Step 4's water soaks in bursts, so first wait (up to 8 s) for a second with the count still.
  for (let t = 0, last = NaN, still = 0; t < 8000 && still < 4; t += 250) { const n = await particles(); still = n === last ? still + 1 : 0; last = n; await wait(250); }
  const idle = await particles();
  await wait(1100);
  before = await particles();
  const drift = idle - before;
  await click(P(0.85, 0.2));
  after = await peak(1100);
  r = await last();
  const placed = after - before;
  record('svg: a gravel star placed', r?.report.made === 'grains' && placed <= r.report.particles && placed >= r.report.particles - 2 * drift && Math.max(r.w, r.h) <= 64 && Math.max(r.w, r.h) >= 56, { size, report: r?.report, w: r?.w, h: r?.h, before, after, drift });

  // 6. A hot-cored sand circle: centre 400 C, edge 20 C.
  await kind('circle');
  await material('sand');
  if ((await page.getAttribute('#shape-split', 'aria-pressed')) !== 'true') await page.click('#shape-split');
  const tc = await set('shape-tc', '400 °C'), te = await set('shape-te', '20 °C');
  await drag(P(0.3, 0.55), P(0.33, 0.55));
  await wait(300);
  r = await last();
  record('circle: sand, hot core and cold shell', tc && te && r?.report.t_centre === 400 && r.report.t_edge === 20,
    { report: r?.report, pack: await text('shape-pack-why'), temp: await text('shape-temp-why') });
  await page.click('#shape-split');

  // 7. Snow at 20 C: the panel says it melts on arrival.
  await material('snow');
  await set('shape-tc', '20 °C');
  const melt = await text('shape-temp-why');
  await drag(P(0.5, 0.6), P(0.52, 0.6));
  await wait(300);
  r = await last();
  record('circle: snow at 20 C melts on arrival', /melts on arrival/.test(melt) && r?.report.made === 'grains', { temp: melt, report: r?.report });
  await set('shape-tc', 'bar');

  // 8. Concrete: dropped, one body; hung, fixed ground. It does not pack.
  await kind('rect');
  await material('concrete');
  const packWhy = await text('shape-pack-why');
  await page.click('#shape-drop');
  await drag(P(0.12, 0.6), P(0.18, 0.66));
  await wait(300);
  const body = await last();
  await page.click('#shape-hang');
  await drag(P(0.12, 0.75), P(0.18, 0.8));
  await wait(300);
  const ground = await last();
  record('rect: concrete drops as a body, hangs as ground', body?.report.made === 'body' && ground?.report.made === 'ground', { packWhy, body: body?.report, ground: ground?.report });
  await page.click('#shape-drop');

  // 9. The pen draws as it always has: here sand, picked under a shape and kept.
  await kind('circle');
  await material('sand');
  await kind('pen');
  before = await particles();
  const n2 = await page.evaluate(() => globalThis.jpShapes.length);
  await drag(P(0.7, 0.7), P(0.78, 0.72));
  await wait(800);
  after = await particles();
  const n3 = await page.evaluate(() => globalThis.jpShapes.length);
  record('pen: freehand as before', after > before && n3 === n2, { before, after });

  if (errors.length) record('page errors', false, { errors });
} catch (e) {
  record('drive', false, { error: String(e).split('\n')[0] });
}
if (out) writeFileSync(out, JSON.stringify({ url, steps, errors }, null, 1));
await browser.close();
process.exit(ok ? 0 : 1);
