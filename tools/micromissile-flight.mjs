// The micromissile's flight (pixel-game-4#236, #251): Tank 1 on the tankfield picks its micromissiles (E twice), lays
// on a point ahead and fires one burst; the flying objects are read back at 10 Hz until they are gone. Prints the
// series and a summary: rounds out, burn speed, the farthest any got from the muzzle, the time to the last one's end.
// node tools/micromissile-flight.mjs [url]
import { createRequire } from 'node:module';
const require = createRequire('/Users/robin/Projects/node_modules/');
const { chromium } = require('playwright');

const url = process.argv[2] ?? 'https://pixel-game-4.projects.localhost/b/toyscale/?start=tankfield';
const browser = await chromium.launch({
  channel: 'chromium',
  args: ['--ignore-certificate-errors', '--enable-unsafe-webgpu', '--enable-gpu', '--ignore-gpu-blocklist', '--use-angle=metal'],
});
const page = await browser.newPage({ viewport: { width: 1400, height: 900 }, ignoreHTTPSErrors: true });
const errors = [];
page.on('pageerror', (e) => errors.push(e.message));
const wait = (ms) => page.waitForTimeout(ms);
const st = () => page.evaluate(() => jpControl.state());
await page.goto(url);
await page.waitForSelector('.pane canvas:not(.over)', { timeout: 15000 });
await page.waitForFunction(() => !document.getElementById('status').textContent.startsWith('loading'), null, { timeout: 30000 });
await page.waitForFunction(() => jpControl.state().list.length >= 4, null, { timeout: 15000 }).catch(() => {});
await wait(2500);
for (let k = 0; k < 8 && (await st()).chosen !== 'Tank 1'; k++) { await page.keyboard.press('c'); await wait(60); }
const box = await page.evaluate(() => { const r = document.querySelector('.pane canvas').getBoundingClientRect(); return [r.left, r.top, r.width, r.height]; });
await page.mouse.move(box[0] + box[2] * 0.6, box[1] + box[3] * 0.3);
await wait(3000);
await page.keyboard.press('e'); await wait(100);
await page.keyboard.press('e'); await wait(100);
const weapon = await page.evaluate(() => { const m = jpControl.mounts().find((m) => m.label === 'Tank 1'); return m.weapons[m.sel]; });
const muzzle = await page.evaluate(() => jpControl.mounts().find((m) => m.label === 'Tank 1').row.muzzle);
const px = await page.evaluate(() => jpGuns.view.pixel_size ? jpGuns.view.pixel_size() : null);
await page.mouse.down(); await wait(60); await page.mouse.up();
const rows = [];
let seen = 0;
for (let i = 0; i < 60; i++) {
  await wait(100);
  const o = await page.evaluate(() => JSON.parse(jpGuns.view.objects()).rows.map((r) => ({ at: r.at_px, v: r.velocity_m_s, age: r.age_s })));
  rows.push({ i, n: o.length, rows: o.map((r) => ({ at: r.at.map((x) => +x.toFixed(1)), v: +Math.hypot(...r.v).toFixed(2), age: +r.age.toFixed(2) })) });
  seen = Math.max(seen, o.length);
  if (seen && !o.length) break;
}
console.log(JSON.stringify({ series: 'micromissile', rows }));
const all = rows.flatMap((r) => r.rows);
const far = Math.max(0, ...all.map((r) => Math.hypot(r.at[0] - muzzle[0], r.at[1] - muzzle[1])));
console.log(JSON.stringify({ weapon: weapon?.name, row: weapon?.row, shots: weapon?.shots, rounds_seen: seen, top_speed_m_s: Math.max(0, ...all.map((r) => r.v)),
  farthest_px: +far.toFixed(1), last_age_s: Math.max(0, ...all.map((r) => r.age)), samples: rows.length, errors, pixel: px }));
await browser.close();
