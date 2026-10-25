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
  const row = (label, s) => console.log(`${((Date.now() - t0) / 1000).toFixed(1).padStart(5)} ${label.padEnd(8)} fig ${s.x},${s.y}${s.ground ? ' on' : ''}  ${s.gun}  ground ${s.cells}  particles ${s.particles}  refused ${s.refused}  sub ${s.sub} vmax ${s.vmax}  shots ${s.shots}  broken ${s.broken}  chips home ${s.chips}  rounds ${s.rounds}  ricochets ${s.ricochets}  ticks ${s.ticks}`);
  const watch = async (label, secs) => {
    let s, peak = 0;
    for (let t = 0; t < secs; t += 0.5) { await page.waitForTimeout(500); s = await read(); row(label, s); peak = Math.max(peak, s.vmax); }
    return { ...s, vmax: peak };
  };
  const start = await watch('stand', 1.5);
  if (!start.ground) fail(`figure not standing: y ${start.y}`);
  await page.screenshot({ path: `${out}/0-start.png` });
  await page.evaluate(() => globalThis.demo.keys.add('d'));
  const walked = await watch('walk', 0.5);
  await page.evaluate(() => globalThis.demo.keys.delete('d'));
  if (walked.x <= start.x + 20) fail(`figure did not walk: x ${start.x} to ${walked.x}`);

  // Each gun at the ground ahead and at the bunker behind, scored by the ground it breaks.
  // Then the rifle into the pool: small splashes, no blow-up (vmax stays near the splash speed).
  const plan = [[0, 'rifle', 'ground'], [1, 'shotgun', 'bunker'], [2, 'grenade', 'ground'], [0, 'rifle', 'pool']];
  for (const [n, [i, name, target]] of plan.entries()) {
    const before = await read();
    await page.evaluate(([i, target]) => {
      const d = globalThis.demo, [bx, by, bw, bh] = d.level.bunker;
      d.choose(i);
      const [p0, p1] = d.level.pool, px = (p0 + p1) / 2;
      const at = target === 'bunker' ? { x: bx + bw, y: by + bh / 2 } : target === 'pool' ? { x: px, y: d.level.top(Math.round(px)) + 4 } : { x: d.fig.x + 40, y: d.level.top(Math.round(d.fig.x + 40)) - 2 };
      Object.assign(d.mouse, at, { left: true });
    }, [i, target]);
    const after = await watch(target === 'pool' ? 'pool' : name, 2.5);
    await page.evaluate(() => { globalThis.demo.mouse.left = false; });
    await page.screenshot({ path: `${out}/${n + 1}-${name}-${target}.png` });
    const broke = after.broken - before.broken;
    if (after.gun !== name) fail(`weapon ${name} not chosen: ${after.gun}`);
    if (target === 'pool') { if (after.vmax > 12) fail(`rifle into the pool: vmax ${after.vmax} m/s`); continue; }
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
