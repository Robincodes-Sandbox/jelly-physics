// The blast demo (public/demo/) in headless Chromium on Metal, driven through `globalThis.demo`: the figure stands and
// walks, the plasma melts the rock platform above, the rifle chips the brick one, then the melt is watched as it
// hangs and drips. Prints the page's numbers each half second and writes stills to target/demo-check/; non-zero on a
// page error, a figure that falls through, or a gun that takes nothing.
// node tools/demo-check.mjs [url]
import { createRequire } from 'node:module';
import { mkdirSync } from 'node:fs';
const require = createRequire('/Users/robin/Projects/node_modules/');
const { chromium } = require('playwright');

const url = process.argv[2] ?? 'https://pixel-game-4.projects.localhost/demo/';
const out = 'target/demo-check';
mkdirSync(out, { recursive: true });
const browser = await chromium.launch({
  channel: 'chromium',
  args: ['--ignore-certificate-errors', '--enable-unsafe-webgpu', '--enable-gpu', '--ignore-gpu-blocklist', '--use-angle=metal'],
});
const errors = [];
setTimeout(() => { console.log('WRONG  deadline'); process.exit(1); }, 60000).unref();
let ok = true;
const fail = (why) => { console.log(`WRONG  ${why}`); ok = false; };
try {
  const page = await browser.newPage({ viewport: { width: 1400, height: 900 }, ignoreHTTPSErrors: true });
  page.on('pageerror', (e) => errors.push(e.message));
  page.on('console', (m) => { if (m.type() === 'error' || m.type() === 'warning') console.log(`console ${m.text()}`); });
  await page.goto(url, { waitUntil: 'commit' });
  console.log('loaded');
  await page.waitForFunction(() => globalThis.demo || document.getElementById('why')?.textContent, null, { timeout: 30000 }).catch(() => {});
  console.log('why', await page.evaluate(() => document.getElementById('why')?.textContent), 'demo', await page.evaluate(() => !!globalThis.demo));
  const read = () => page.evaluate(() => {
    const d = globalThis.demo;
    return { x: +d.fig.x.toFixed(1), y: +d.fig.y.toFixed(1), ground: d.fig.ground, cells: d.cells(), particles: d.lava(), ...d.stats };
  });
  const row = (label, s) => console.log(`${label.padEnd(8)} fig ${s.x},${s.y}${s.ground ? ' on' : ''}  cells ${s.cells}  particles ${s.particles}  shots ${s.shots}  removed ${s.removed}  melted ${s.melted}  ticks ${s.ticks}`);
  const watch = async (label, secs) => {
    let s;
    for (let t = 0; t < secs; t += 0.5) { await page.waitForTimeout(500); s = await read(); row(label, s); }
    return s;
  };
  console.log(`plasma ${await page.evaluate(() => globalThis.demo.speed_ms.toFixed(2))} m/s`);
  const start = await watch('stand', 1);
  if (!start.ground || start.y < 60) fail(`figure not standing on the brick ledge: y ${start.y}`);
  await page.evaluate(() => globalThis.demo.keys.add('d'));
  const walked = await watch('walk', 0.5);
  await page.evaluate(() => globalThis.demo.keys.delete('d'));
  if (walked.x <= start.x + 20) fail(`figure did not walk: x ${start.x} to ${walked.x}`);

  // Plasma up and right into the underside of the rock platform (190..300, 84..100).
  await page.evaluate(() => Object.assign(globalThis.demo.mouse, { x: 200, y: 104, right: true }));
  const melt = await watch('plasma', 3);
  await page.evaluate(() => { globalThis.demo.mouse.right = false; });
  await page.screenshot({ path: `${out}/1-plasma.png` });
  if (melt.melted < 20) fail(`plasma melted ${melt.melted} cells in 3 s`);

  // The rifle at the brick platform's edge (40..150, 50..64), from where the figure stands.
  const before = await read();
  await page.evaluate(() => Object.assign(globalThis.demo.mouse, { x: 150, y: 57, left: true }));
  const shot = await watch('rifle', 3);
  await page.evaluate(() => { globalThis.demo.mouse.left = false; });
  if (shot.removed - before.removed < 5) fail(`rifle took ${shot.removed - before.removed} cells in ${shot.shots - before.shots} shots`);

  const hang = await watch('hang', 4);
  await page.screenshot({ path: `${out}/2-hang.png` });
  if (hang.y < 4) fail('figure fell out of the world');
} catch (e) {
  fail(e.message.split('\n')[0]);
}
for (const e of errors) fail(`page error: ${e}`);
await browser.close();
console.log(ok ? 'ok' : 'WRONG');
process.exit(ok ? 0 : 1);
