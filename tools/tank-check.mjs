// The tank and the control selector in the viewer (pixel-game-4#223, #234), checked from the viewer's own state
// (jpControl, the view's vehicles), not from pictures. The tankfield start at x10 has two tanks: with the cursor
// selected neither moves under the keys; selected, only that one drives; clicks reach no tool; the pad's Y and left
// stick do the same; removing the driven one falls back to the cursor. Non-zero on any miss.
// node tools/tank-check.mjs [url]
import { createRequire } from 'node:module';
const require = createRequire('/Users/robin/Projects/node_modules/');
const { chromium } = require('playwright');

const url = process.argv[2] ?? 'https://pixel-game-4.projects.localhost/b/toyscale/?start=tankfield';
const browser = await chromium.launch({
  channel: 'chromium',
  args: ['--ignore-certificate-errors', '--enable-unsafe-webgpu', '--enable-gpu', '--ignore-gpu-blocklist', '--use-angle=metal'],
});
const page = await browser.newPage({ viewport: { width: 1400, height: 900 }, ignoreHTTPSErrors: true });
await page.addInitScript(() => {
  const pad = { id: 'Xbox Wireless Controller (STANDARD GAMEPAD)', index: 0, connected: false, mapping: 'standard', timestamp: 0,
    axes: [0, 0, 0, 0], buttons: Array.from({ length: 17 }, () => ({ pressed: false, touched: false, value: 0 })) };
  globalThis.stubPad = pad;
  navigator.getGamepads = () => [pad.connected ? pad : null, null, null, null];
});
const errors = [];
page.on('console', (m) => { if (m.type() === 'error') errors.push(m.text()); if (process.env.CONSOLE) console.log('console', m.type(), m.text().slice(0, 300)); });
page.on('pageerror', (e) => errors.push(`pageerror ${e.message} ${(e.stack ?? '').split('\n').slice(0, 6).join(' / ')}`));
const wait = (ms) => page.waitForTimeout(ms);
const results = [];
let ok = true;
const check = (name, pass, got) => { results.push(`${pass ? 'ok  ' : 'MISS'}  ${name}${got === undefined ? '' : `  (${JSON.stringify(got)})`}`); if (!pass) ok = false; };
const tanks = () => page.evaluate(() => JSON.parse(jpDebug.view()?.vehicles() ?? '[]'));
const st = () => page.evaluate(() => jpControl.state());
const hold = async (key, ms) => { await page.keyboard.down(key); await wait(ms); await page.keyboard.up(key); };
// Each tank's x moved over `ms` of `act`, world pixels, the fastest speed and the most throttle seen, sampled at 10 Hz.
// A tank not driven has no throttle; one left on the sand may still settle a pixel or two.
const still = (v) => v.throttle === 0 && Math.abs(v.dx) < 3;
async function moved(act, ms) {
  const a = await tanks();
  const fast = {}, thr = {};
  const run = act();
  for (let t = 0; t < ms; t += 100) {
    for (const v of await tanks()) { fast[v.id] = Math.max(fast[v.id] ?? 0, v.speed); thr[v.id] = Math.max(thr[v.id] ?? 0, Math.abs(v.throttle)); }
    await wait(100);
  }
  await run;
  await wait(400);
  const b = await tanks();
  return a.map((v) => ({ id: v.id, dx: +((b.find((w) => w.id === v.id)?.x ?? NaN) - v.x).toFixed(1), top: +(fast[v.id] ?? 0).toFixed(2), throttle: thr[v.id] ?? 0 }));
}

try {
  await page.goto(url);
  await page.waitForSelector('.pane canvas:not(.over)', { timeout: 15000 });
  await page.waitForFunction(() => !document.getElementById('status').textContent.startsWith('loading'), null, { timeout: 30000 });
  await page.waitForFunction(() => jpControl.state().list.length >= 5, null, { timeout: 15000 }).catch(() => {});
  // The bands were written at x10 and follow the rows' laws at the page's scale k (ADR 0107): the rifle is drawn at x1,
  // so its momentum goes as k^3.5 and the x10 band as (k/10)^3.5. At x10 it is the band as written.
  const pageK = await page.evaluate(() => jpDebug.scale());
  const jBand = 1000 * (pageK / 10) ** 3.5;
  let s = await st();
  check('the selector lists Cursor, Tank 1, Tank 2, Turret 1, Loader 1', JSON.stringify(s.list) === '["Cursor","Tank 1","Tank 2","Turret 1","Loader 1"]', s.list);
  check('the selector is in the top bar', await page.evaluate(() => !!document.querySelector('#ctl .drop-btn') && !document.getElementById('ctl').hidden));
  await wait(3000);
  const [t1, t2] = await tanks();
  check('two tanks stand on the ground', !!t1 && !!t2 && t1.speed < 0.2 && t2.speed < 0.2, [t1, t2]);
  await page.mouse.move(700, 450);
  let m = await moved(() => hold('ArrowRight', 1500), 1500);
  check('Cursor: the keys move neither tank', m.every((v) => v.throttle === 0 && Math.abs(v.dx) < 1), m);

  await page.keyboard.press('c');
  s = await st();
  check('C selects Tank 1', s.chosen === 'Tank 1', s.chosen);
  check('the mark shows over it', await page.evaluate(() => !document.querySelector('.ctl-mark').hidden));
  m = await moved(() => hold('ArrowRight', 2500), 2500);
  check('Tank 1 drives right, Tank 2 stays', m[0].dx > 20 && still(m[1]), m);
  const parts0 = await page.evaluate(() => jpDebug.view().particles());
  const box = await page.locator('.pane canvas:not(.over)').boundingBox();
  await page.mouse.move(box.x + box.width * 0.5, box.y + box.height * 0.3);
  const g0 = await page.evaluate(() => jpControl.mounts()[0].weapons[0].shots);
  await page.mouse.down(); await wait(300);
  const brush = await page.evaluate(() => jpDebug.pad().pointer.down);
  await wait(300); await page.mouse.up(); await wait(300);
  const parts1 = await page.evaluate(() => jpDebug.view().particles());
  const g1 = await page.evaluate(() => jpControl.mounts()[0].weapons[0].shots);
  // The click is the trigger (#243): the main gun fires and no tool takes the press (the round's strike may throw a
  // few particles loose, so the count is reported, not held).
  check('driving, a click fires the main gun and reaches no tool', !brush && g1 - g0 === 1, { brush, shots: g1 - g0, particles: parts1 - parts0 });
  // The reload, before space is tried.
  for (let k = 0; k < 80 && (await page.evaluate(() => jpControl.mounts()[0].weapons[0].wait)) > 0; k++) await wait(100);

  // Laying and firing: up raises the gun; space fires once, the reload holds the next; the hull takes the recoil.
  await hold('ArrowUp', 800);
  await wait(300);
  const laid = (await tanks())[0].elevation;
  check('up lays the gun higher', laid > 8, laid);
  // Space is the trigger (#243): the main gun's one round, then its reload holds the next.
  const shots = () => page.evaluate(() => jpControl.mounts()[0].weapons[0]);
  const w0 = await shots();
  await page.keyboard.press(' '); await wait(300);
  await page.keyboard.press(' '); await wait(300);
  const w1 = await shots();
  check('space fires the main gun once, the reload holds the second', w1.shots - w0.shots === 1 && w1.last?.j > jBand && w1.wait > 1.5, { shots: w1.shots - w0.shots, j: w1.last?.j, jBand: +jBand.toFixed(2), wait: w1.wait });
  await page.keyboard.press('c');
  s = await st();
  check('C again selects Tank 2', s.chosen === 'Tank 2', s.chosen);
  m = await moved(() => hold('ArrowLeft', 2000), 2000);
  check('Tank 2 (facing left) drives left, Tank 1 stays', m[1].dx < -15 && still(m[0]), m);

  await page.keyboard.press('Escape');
  check('Escape goes back to the cursor', (await st()).chosen === 'Cursor', (await st()).chosen);

  // The pad: Y steps to Tank 1, the left stick drives it.
  await page.evaluate(() => { stubPad.connected = true; });
  await wait(200);
  const tapY = async () => { await page.evaluate(() => { stubPad.buttons[3] = { pressed: true, touched: true, value: 1 }; }); await wait(100); await page.evaluate(() => { stubPad.buttons[3] = { pressed: false, touched: false, value: 0 }; }); await wait(100); };
  await tapY();
  check('pad Y selects Tank 1', (await st()).chosen === 'Tank 1', (await st()).chosen);
  m = await moved(async () => { await page.evaluate(() => { stubPad.axes = [-1, 0, 0, 0]; }); await wait(1500); await page.evaluate(() => { stubPad.axes = [0, 0, 0, 0]; }); }, 1500);
  check('the left stick drives Tank 1 back, Tank 2 stays', m[0].dx < -5 && still(m[1]), m);
  await tapY();
  check('pad Y steps on to Tank 2', (await st()).chosen === 'Tank 2', (await st()).chosen);

  // Removing the driven tank falls back to the cursor.
  await page.evaluate(() => { const k = jpControl.keys().find((t) => t.label === 'Tank 2'); jpDebug.view().remove_vehicle(k.id); });
  await wait(300);
  s = await st();
  check('Tank 2 gone: back to the cursor, Tank 1 listed', s.chosen === 'Cursor' && JSON.stringify(s.list) === '["Cursor","Tank 1","Turret 1","Loader 1"]', s);
  check('the mark is hidden', await page.evaluate(() => document.querySelector('.ctl-mark').hidden));
  check('no errors', errors.length === 0, errors.slice(0, 3));
} catch (e) {
  check('ran to the end', false, String(e).split('\n')[0] + ' | errors: ' + errors.slice(0, 3).join(' ; ') + ' | status: ' + await page.evaluate(() => document.getElementById('status').textContent + ' | ' + (document.getElementById('notice')?.textContent ?? '')).catch(() => '?'));
}
console.log(results.join('\n'));
await browser.close();
process.exit(ok ? 0 : 1);
