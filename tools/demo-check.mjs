// The blast demo (public/demo/) in headless Chromium on Metal, driven through `globalThis.demo`: the figure stands and
// walks, then the rifle, shotgun and grenade are each fired for 2.5 s at the ground and the bunker, scored by
// the cells the engine breaks; the chips must come back to it as grains. Prints the page's numbers each half second and writes stills to target/demo-check/; non-zero on a
// page error, a figure that falls through, a gun that takes nothing, or an engine canvas whose air is not clear or
// whose matter is not opaque over the backdrop (pixel-game-4#13).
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
  // The engine's canvas read back in the frame it was drawn (pixel-game-4#13): at the centre of every world pixel whose
  // 3 by 3 neighbourhood is all one kind, empty air must be clear (alpha 0, or partly for smoke and steam) and ground and
  // liquid opaque, so the backdrop shows only through the air.
  const clearCheck = async (label) => {
    const a = await page.evaluate(() => new Promise((done) => requestAnimationFrame(() => {
      const d = globalThis.demo, v = document.getElementById('view'), occ = d.occupancy(), { W, H } = d;
      const g = new OffscreenCanvas(v.width, v.height).getContext('2d');
      g.drawImage(v, 0, 0);
      const px = g.getImageData(0, 0, v.width, v.height).data;
      const n = { air: [0, 0, 0], ground: [0, 0, 0], liquid: [0, 0, 0] };
      const name = ['air', 'ground', null, 'liquid'];
      for (let y = 1; y < H - 1; y++) for (let x = 1; x < W - 1; x++) {
        const k = occ[y * W + x];
        if (!name[k]) continue;
        let one = true;
        for (let j = -1; j <= 1 && one; j++) for (let i = -1; i <= 1; i++) if (occ[(y + j) * W + x + i] !== k) { one = false; break; }
        if (!one) continue;
        const cx = Math.floor(((x + 0.5) / W) * v.width), cy = Math.floor((1 - (y + 0.5) / H) * v.height);
        const al = px[(cy * v.width + cx) * 4 + 3];
        n[name[k]][al === 0 ? 0 : al === 255 ? 2 : 1]++;
      }
      done({ clear: d.clear, n });
    })));
    const pct = (c, i) => `${((100 * c[i]) / Math.max(1, c[0] + c[1] + c[2])).toFixed(2)}%`;
    const { air, ground, liquid } = a.n;
    console.log(`alpha  ${label.padEnd(6)} clear_air ${a.clear}  air ${pct(air, 0)} clear ${pct(air, 1)} partial ${pct(air, 2)} opaque (${air[0] + air[1] + air[2]} px)  ground ${pct(ground, 2)} opaque (${ground[0] + ground[1] + ground[2]})  liquid ${pct(liquid, 2)} opaque (${liquid[0] + liquid[1] + liquid[2]})`);
    if (!a.clear) { fail('the engine canvas did not take clear air'); return; }
    if (air[2] > 0.01 * (air[0] + air[1] + air[2])) fail(`${label}: ${pct(air, 2)} of the air is opaque`);
    if (ground[0] + ground[1] > 0.001 * (ground[0] + ground[1] + ground[2])) fail(`${label}: ${pct(ground, 2)} of the ground is opaque`);
    if (liquid[0] + liquid[1] > 0.01 * (liquid[0] + liquid[1] + liquid[2])) fail(`${label}: ${pct(liquid, 2)} of the liquid is opaque`);
  };
  const watch = async (label, secs) => {
    let s, peak = 0;
    for (let t = 0; t < secs; t += 0.5) { await page.waitForTimeout(500); s = await read(); row(label, s); peak = Math.max(peak, s.vmax); }
    return { ...s, vmax: peak };
  };
  const start = await watch('stand', 1.5);
  if (!start.ground) fail(`figure not standing: y ${start.y}`);
  await clearCheck('stand');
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
  await clearCheck('rest');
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
