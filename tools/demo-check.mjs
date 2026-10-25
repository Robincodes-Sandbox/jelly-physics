// The blast demo (public/demo/) in headless Chromium on Metal, driven through `globalThis.demo`: the figure stands and
// walks, then the rifle, shotgun and grenade are each fired for 2.5 s at the ground and the bunker, scored by
// the cells the engine breaks; the chips must come back to it as grains. Prints the page's numbers each half second and writes stills to target/demo-check/; non-zero on a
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
setTimeout(() => { console.log('WRONG  deadline'); process.exit(1); }, 120000).unref();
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
    return { x: +d.fig.x.toFixed(1), y: +d.fig.y.toFixed(1), ground: d.fig.ground, gun: d.gun(), cells: d.occupied(), particles: d.particles(), refused: d.refused(), sub: d.substeps(), vmax: +d.vmax().toFixed(1), ...d.flying(), ...d.stats };
  });
  const t0 = Date.now();
  const row = (label, s) => console.log(`${((Date.now() - t0) / 1000).toFixed(1).padStart(5)} ${label.padEnd(8)} fig ${s.x},${s.y}${s.ground ? ' on' : ''}  ${s.gun}  ground ${s.cells}  particles ${s.particles}  refused ${s.refused}  sub ${s.sub} vmax ${s.vmax}  shots ${s.shots}  broken ${s.broken}  chips home ${s.chips}  flying ${s.chips_flying ?? 0}  rounds ${s.rounds}  ricochets ${s.ricochets}  ticks ${s.ticks}`);
  const watch = async (label, secs) => {
    let s;
    for (let t = 0; t < secs; t += 0.5) { await page.waitForTimeout(500); s = await read(); row(label, s); }
    return s;
  };
  const start = await watch('stand', 1.5);
  if (!start.ground) fail(`figure not standing: y ${start.y}`);
  await page.screenshot({ path: `${out}/0-start.png` });
  await page.evaluate(() => globalThis.demo.keys.add('d'));
  const walked = await watch('walk', 0.5);
  await page.evaluate(() => globalThis.demo.keys.delete('d'));
  if (walked.x <= start.x + 20) fail(`figure did not walk: x ${start.x} to ${walked.x}`);

  // Each gun at the ground ahead and at the bunker behind, scored by the ground it breaks.
  const aims = { rifle: 'ground', shotgun: 'bunker', grenade: 'ground' };
  for (const [i, name] of ['rifle', 'shotgun', 'grenade'].entries()) {
    const before = await read();
    await page.evaluate(([i, target]) => {
      const d = globalThis.demo, [bx, by, bw, bh] = d.level.bunker;
      d.choose(i);
      const at = target === 'bunker' ? { x: bx + bw, y: by + bh / 2 } : { x: d.fig.x + 40, y: d.level.top(Math.round(d.fig.x + 40)) - 2 };
      Object.assign(d.mouse, at, { left: true });
    }, [i, aims[name]]);
    const after = await watch(name, 2.5);
    await page.evaluate(() => { globalThis.demo.mouse.left = false; });
    await page.screenshot({ path: `${out}/${i + 1}-${name}.png` });
    const broke = after.broken - before.broken;
    if (after.gun !== name) fail(`weapon ${name} not chosen: ${after.gun}`);
    if (broke < 5) fail(`${name} broke ${broke} cells in ${after.shots - before.shots} shots`);
  }
  const rest = await watch('rest', 3);
  await page.screenshot({ path: `${out}/4-rest.png` });
  if (rest.chips < 10) fail(`only ${rest.chips} chips came back to the engine`);
  if (rest.y < 4) fail('figure fell out of the world');
} catch (e) {
  fail(e.message.split('\n')[0]);
}
for (const e of errors) fail(`page error: ${e}`);
await browser.close();
console.log(ok ? 'ok' : 'WRONG');
process.exit(ok ? 0 : 1);
