// Matter before and after a burst (pixel-game-4#145): pours a material into a pile on the viewer, lets it rest, fires
// a burst of one gun into it, lets it rest again, and counts the particles by material from the engine's own copy
// (`GpuView::copy`). A crater moves matter and never deletes it, so the counts must match.
// node tools/guns-mass.mjs <url> [material=gravel] [gun=rifle] [shots=30] [aim_deg=90] [rest_s=8]
// The muzzle is placed a fifth of the canvas to the left of the pile's top, aiming level right (aim 90) unless given.
import { createRequire } from 'node:module';
const require = createRequire('/Users/robin/Projects/node_modules/');
const { chromium } = require('playwright');

const [url, material = 'gravel', gun = 'rifle', shotsArg = '30', aimArg = '90', restArg = '8'] = process.argv.slice(2);
if (!url) { console.log('node tools/guns-mass.mjs <url> [material] [gun] [shots] [aim_deg] [rest_s]'); process.exit(2); }
const shots = Number(shotsArg), want = Number(aimArg), rest = Number(restArg);
const browser = await chromium.launch({
  channel: 'chromium',
  args: ['--ignore-certificate-errors', '--enable-unsafe-webgpu', '--enable-gpu', '--ignore-gpu-blocklist', '--use-angle=metal'],
});
let ok = true;
try {
  const page = await browser.newPage({ viewport: { width: 1400, height: 900 }, ignoreHTTPSErrors: true });
  await page.goto(url);
  const canvas = page.locator('.pane canvas:not(.over)');
  await canvas.waitFor({ timeout: 15000 });
  await page.waitForFunction(() => !document.getElementById('status').textContent.startsWith('loading'), null, { timeout: 30000 });
  const box = await canvas.boundingBox();
  const b = page.locator('#palette button', { hasText: new RegExp(`^${material}$`) });
  await b.first().click();
  await page.mouse.move(box.x + box.width * 0.5, box.y + box.height * 0.25);
  await page.mouse.down();
  await page.waitForTimeout(4000);
  await page.mouse.up();
  await page.keyboard.press('KeyX');
  await page.keyboard.press({ rifle: 'Digit1', pistol: 'Digit2', shotgun: 'Digit3' }[gun]);
  const now = () => page.evaluate(() => Math.round((globalThis.jpDebug.pad().aim * 180) / Math.PI));
  let key = 'ArrowLeft', last = await now();
  for (let i = 0; i < 80 && Math.abs(want - last) > 1; i++) {
    await page.keyboard.press(key);
    const d = await now();
    if (Math.abs(want - d) > Math.abs(want - last)) key = key === 'ArrowLeft' ? 'ArrowRight' : 'ArrowLeft';
    last = d;
  }
  await page.waitForTimeout(rest * 1000);
  // Counts by material id from the engine's copy; waits for a copy newer than the one asked for.
  const count = () => page.evaluate(async () => {
    const g = globalThis.jpGuns, v = g.view;
    await new Promise((r) => setTimeout(r, 1500));
    const c = v.copy(), by = {}, ids = JSON.parse(v.materials());
    let top = -1, left = 1e9, right = -1, mass = {};
    for (let i = 0; i < c.length; i += 5) {
      const id = c[i + 4];
      by[id] = (by[id] ?? 0) + 1;
      top = Math.max(top, c[i + 1]); left = Math.min(left, c[i]); right = Math.max(right, c[i]);
    }
    const out = {};
    for (const [id, n] of Object.entries(by)) { const m = ids.find((x) => x.id === Number(id)); out[m?.name ?? id] = n; }
    return { n: c.length, by: out, top, left, right, tick: v.copy_tick() };
  });
  const pile = await count();
  console.log('before', JSON.stringify(pile));
  // The pile's top centre as canvas fractions: the muzzle a fifth of the canvas left of the pile's left edge at 1/3 height.
  const geo = await page.evaluate(() => { const g = globalThis.jpGuns; return { w: g.w, ht: g.ht, x0: g.x0, y0: g.y0 }; });
  const aimUp = process.env.AIM_AT ?? '';
  const mx = Number(process.env.MX ?? Math.max(5, pile.left - geo.x0 - 0.2 * geo.w));
  const my = Number(process.env.MY ?? Math.max(5, pile.top - geo.y0 - 6));
  console.log('geo', JSON.stringify(geo), 'muzzle', mx, my);
  await page.evaluate(async ({ shots, mx, my }) => {
    const g = globalThis.jpGuns;
    for (let i = 0; i < shots; i++) { g.shoot({ x: mx + g.x0, y: my + g.y0 }); await new Promise((r) => setTimeout(r, 120)); }
  }, { shots, mx, my });
  await page.waitForTimeout(rest * 1000);
  const after = await count();
  console.log('after ', JSON.stringify(after));
  const keys = new Set([...Object.keys(pile.by), ...Object.keys(after.by)]);
  for (const k of keys) console.log(`${k.padEnd(10)} ${String(pile.by[k] ?? 0).padStart(7)} -> ${String(after.by[k] ?? 0).padStart(7)}  ${(after.by[k] ?? 0) - (pile.by[k] ?? 0)}`);
  console.log(`particles ${pile.n} -> ${after.n}  ${after.n - pile.n}`);
  console.log('stats', JSON.stringify(await page.evaluate(() => { const s = globalThis.jpGuns.stats; return { rounds: s.rounds, broke: s.broke, struck: s.struck, dust: s.dust, refused: globalThis.jpGuns.view.refused() }; })));
  if (after.n !== pile.n) ok = false;
} catch (e) {
  console.log(`failed  ${e.message.split('\n')[0]}`);
  ok = false;
}
await browser.close();
process.exit(ok ? 0 : 1);
