// Drives the viewer with a stand-in controller (navigator.getGamepads stubbed, the standard layout an Xbox pad reports)
// and checks each control from the viewer's own state (jpDebug.pad()), not from pictures. Non-zero on any miss.
// node tools/pad-check.mjs [url]     (add ?gpu=0 to the url for the CPU path)
import { createRequire } from 'node:module';
const require = createRequire('/Users/robin/Projects/node_modules/');
const { chromium } = require('playwright');

const url = process.argv[2] ?? 'https://pixel-game-4-tidy.projects.localhost/';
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
page.on('console', (m) => { if (m.type() === 'error') errors.push(m.text()); });
page.on('pageerror', (e) => errors.push(`pageerror ${e.message}`));

const B = { A: 0, B: 1, X: 2, Y: 3, LB: 4, RB: 5, LT: 6, RT: 7, BACK: 8, START: 9, UP: 12, DOWN: 13, LEFT: 14, RIGHT: 15 };
const wait = (ms) => page.waitForTimeout(ms);
const axes = (a) => page.evaluate((a) => { stubPad.axes = a; }, a);
const button = (i, v) => page.evaluate(([i, v]) => { stubPad.buttons[i] = { pressed: v > 0.5, touched: v > 0, value: v }; }, [i, v]);
const tap = async (i) => { await button(i, 1); await wait(80); await button(i, 0); await wait(80); };
const st = () => page.evaluate(() => jpDebug.pad());
const dom = (js) => page.evaluate(js);
const results = [];
let ok = true;
const check = (name, pass, got) => { results.push(`${pass ? 'ok  ' : 'MISS'}  ${name}${got === undefined ? '' : `  (${typeof got === 'string' ? got : JSON.stringify(got)})`}`); if (!pass) ok = false; };

try {
  await page.goto(url);
  await page.waitForSelector('.pane canvas:not(.over)', { timeout: 15000 });
  await page.waitForFunction(() => !document.getElementById('status').textContent.startsWith('loading'), null, { timeout: 30000 });
  const gpuPath = await dom(() => !!jpDebug.view());
  const box = await page.locator('.pane canvas:not(.over)').boundingBox();

  await page.evaluate(() => { stubPad.connected = true; });
  await wait(150);
  const now = await dom(() => document.getElementById('pad-now').textContent);
  check('connect shows in the info panel', now.includes('Xbox'), now);

  // Left stick: right is +90 degrees, full pressure; letting go keeps it.
  await axes([1, 0, 0, 0]); await wait(120); await axes([0, 0, 0, 0]); await wait(120);
  let s = await st();
  check('left stick right: aim +90, full pressure, kept on release', Math.abs(s.aim - Math.PI / 2) < 0.01 && s.level === 1, { aim: +s.aim.toFixed(3), level: s.level });
  await axes([0, 0.5, 0, 0]); await wait(250); await axes([0, 0, 0, 0]); await wait(250);
  s = await st();
  check('left stick half down: aim 0, about 40% pressure', Math.abs(s.aim) < 0.01 && Math.abs(s.level - 0.41) < 0.05, { aim: +s.aim.toFixed(3), level: +s.level.toFixed(3) });
  await axes([-1, 0, 0, 0]); await wait(100); await axes([-0.3, 0, 0, 0]); await wait(30); await axes([0, 0, 0, 0]); await wait(100);
  s = await st();
  check('the spring back does not drop the pressure', Math.abs(s.aim + Math.PI / 2) < 0.01 && s.level === 1, { aim: +s.aim.toFixed(3), level: s.level });
  await axes([0.1, 0.1, 0, 0]); await wait(100);
  check('inside the dead zone nothing moves', (await st()).level === 1);
  await axes([0, 0, 0, 0]);

  // Right stick: half a second right at full tilt crosses about a third of the box.
  const x0 = (await st()).x;
  await axes([0, 0, 1, 0]); await wait(500); await axes([0, 0, 0, 0]); await wait(50);
  s = await st();
  const moved = (s.x - Math.max(x0, box.x)) / box.width;
  check('right stick moves the cursor, cursor shown', s.live && s.pointer.inside && moved > 0.15 && moved < 0.45, { moved: +moved.toFixed(3), live: s.live, inside: s.pointer.inside });
  await axes([0, 0, 0, -1]); await wait(3000); await axes([0, 0, 0, 0]); await wait(50);
  s = await st();
  check('the cursor stays in the box', s.y >= box.y && s.y < box.y + 2, { y: s.y, top: box.y });
  await axes([0, 0, 0, 1]); await wait(800); await axes([0, 0, 0, 0]); await wait(50);

  // Bumpers: the brush size, one step a tap, repeating while held.
  const sizes = await dom(() => [...document.getElementById('brush').options].map((o) => o.value));
  let b0 = sizes.indexOf((await st()).brush);
  await tap(B.RB);
  let b1 = sizes.indexOf((await st()).brush);
  check('RB one size up', b1 === b0 + 1, `${sizes[b0]} to ${sizes[b1]}`);
  await tap(B.LB); await tap(B.LB);
  b1 = sizes.indexOf((await st()).brush);
  check('LB two taps two sizes down', b1 === b0 - 1, `${sizes[b0]} to ${sizes[b1]}`);
  await button(B.RB, 1); await wait(700); await button(B.RB, 0); await wait(50);
  const b2 = sizes.indexOf((await st()).brush);
  check('RB held repeats', b2 >= b1 + 3, `${sizes[b1]} to ${sizes[b2]}`);
  await dom(() => { const s = document.getElementById('brush'); s.value = '16'; s.onchange(); });

  // D-pad: the materials in order, and a row of four.
  const names = await dom(() => [...document.querySelectorAll('#palette button')].map((b) => [b.querySelector('.nm')?.textContent, b.disabled]));
  const usable = names.filter(([, d]) => !d).map(([n]) => n);
  await dom(() => [...document.querySelectorAll('#palette button')].find((b) => b.textContent === 'water').click());
  await tap(B.RIGHT);
  let m = (await st()).material;
  const iw = names.findIndex(([n]) => n === 'water');
  const nextAfter = (i, d) => { let j = i + d; while (names[j]?.[1]) j += Math.sign(d); return names[j]?.[0]; };
  check('d-pad right: the next material', m === nextAfter(iw, 1), `water to ${m}`);
  await tap(B.LEFT);
  check('d-pad left: back', (await st()).material === 'water');
  await tap(B.DOWN);
  m = (await st()).material;
  check('d-pad down: a row of four on', m === nextAfter(iw, 4) || (await st()).mode === 'draw', `water to ${m}`);
  await dom(() => document.getElementById('m-drop').click());
  await dom(() => [...document.querySelectorAll('#palette button')].find((b) => b.textContent === 'water').click());

  // Triggers: pour while RT is held, erase while LT is.
  const particles = () => dom(() => Number((document.getElementById('label').textContent.match(/(\d+) particles/) ?? [])[1]));
  const p0 = await particles();
  await button(B.RT, 1); await wait(800);
  s = await st();
  await button(B.RT, 0); await wait(300);
  const p1 = await particles();
  check('RT held pours', s.pressing === 'pour' && s.pointer.down && !s.pointer.erase && p1 > p0, { pressing: s.pressing, down: s.pointer.down, particles: `${p0} to ${p1}` });
  check('RT let go stops', !(await st()).pointer.down);
  await button(B.LT, 1); await wait(300);
  s = await st();
  check('LT held erases', s.pressing === 'erase' && s.pointer.down && s.pointer.erase);
  await button(B.LT, 0); await wait(100);
  check('LT let go stops', !(await st()).pointer.down);
  await button(B.RT, 0.2); await wait(100);
  check('a trigger under 0.3 does nothing', !(await st()).pointer.down);
  await button(B.RT, 0);

  // Face buttons.
  await tap(B.A);
  check('A: next tool (draw)', (await st()).mode === 'draw');
  await tap(B.A);
  check('A: next tool (heat)', (await st()).mode === 'heat');
  await tap(B.A);
  check('A: next tool (back to the hose)', (await st()).mode === 'drop');
  await tap(B.B);
  check('B: erase on', (await st()).mode === 'erase');
  await tap(B.B);
  check('B: erase off, back to the tool before', (await st()).mode === 'drop');
  await tap(B.X);
  check('X pauses', (await st()).paused === true);
  await tap(B.X);
  check('X resumes', (await st()).paused === false);

  // Y held: the wheel. Right stick picks a material in the hose's ring; letting go takes it.
  await button(B.Y, 1); await wait(100);
  check('Y held opens the wheel', await dom(() => !!document.getElementById('radial')));
  await axes([0, 0, 1, 0]); await wait(100);
  const hot = await dom(() => document.querySelector('#radial .item.hot + .band')?.nextElementSibling?.textContent ?? '');
  const was = (await st()).material;
  await button(B.Y, 0); await wait(100); await axes([0, 0, 0, 0]);
  s = await st();
  check('right stick then let go of Y picks', !(await dom(() => !!document.getElementById('radial'))) && s.material === hot && s.material !== '', { hot, was, now: s.material });
  await button(B.Y, 1); await wait(100); await tap(B.A); await axes([0, 0, -1, 0]); await wait(100);
  const hot2 = await dom(() => document.querySelector('#radial .item.hot + .band')?.nextElementSibling?.textContent ?? '');
  await button(B.Y, 0); await wait(100); await axes([0, 0, 0, 0]);
  s = await st();
  check('in the wheel A shows the next tool (draw)', s.mode === 'draw' && s.material === hot2, { mode: s.mode, material: s.material });
  await button(B.Y, 1); await wait(100); await button(B.Y, 0); await wait(100);
  check('Y tapped with the stick still closes, choosing nothing', !(await dom(() => !!document.getElementById('radial'))) && (await st()).mode === 'draw');
  await dom(() => document.getElementById('m-drop').click());
  await dom(() => [...document.querySelectorAll('#palette button')].find((b) => b.textContent === 'water').click());

  // Start: the quality list, worked from the pad; B closes it, A on another quality asks first, B cancels.
  const resShown = await dom(() => !document.getElementById('res').hidden);
  if (resShown) {
    const listOpen = () => dom(() => !document.querySelector('#res [role=listbox]').hidden);
    await tap(B.START);
    check('Start opens the quality list', await listOpen());
    await tap(B.B);
    check('B closes it', !(await listOpen()));
    await tap(B.START); await tap(B.DOWN);
    const focused = await dom(() => document.activeElement?.dataset.value);
    await tap(B.A);
    const asked = await dom(() => !document.getElementById('ask').hidden);
    check('d-pad down then A asks to restart on the next quality', focused === '2' && asked, { focused, asked });
    await tap(B.B);
    const q = await dom(() => document.querySelector('#res .now').textContent);
    check('B in the dialog cancels', (await dom(() => document.getElementById('ask').hidden)) && q === 'low', q);
  } else check('quality list (hidden on this scene)', true);

  // Back: restart, asked first.
  await dom(() => { document.querySelector('.pane canvas:not(.over)').dataset.mark = '1'; });
  await tap(B.BACK);
  check('Back asks', await dom(() => !document.getElementById('ask').hidden));
  await tap(B.B);
  check('B cancels, no restart', await dom(() => document.getElementById('ask').hidden && document.querySelector('.pane canvas:not(.over)')?.dataset.mark === '1'));
  await tap(B.BACK); await tap(B.A);
  await page.waitForFunction(() => document.querySelector('.pane canvas:not(.over)')?.dataset.mark !== '1', null, { timeout: 15000 });
  check('A confirms, the run restarts', true);
  await wait(1000);

  // The mouse still works beside the pad, and takes the cursor back.
  await page.mouse.move(box.x + box.width * 0.3, box.y + box.height * 0.6);
  await wait(100);
  s = await st();
  check('the mouse takes the cursor back', !s.live && Math.abs(s.x - (box.x + box.width * 0.3)) < 1, { live: s.live, x: s.x });
  await page.keyboard.press('KeyB'); await wait(50);
  check('keys still work', (await st()).mode === 'draw');
  await page.keyboard.press('KeyQ');

  await button(B.RT, 1); await wait(200);
  await page.evaluate(() => { stubPad.connected = false; });
  await wait(150);
  s = await st();
  const gone = await dom(() => document.getElementById('pad-now').textContent);
  check('disconnect lets go and says so', !s.pointer.down && !s.id && gone === 'none connected', { down: s.pointer.down, gone });
  await button(B.RT, 0);
  console.log(`url     ${url}\npath    ${gpuPath ? 'webgpu' : 'cpu'}`);
} catch (e) {
  results.push(`MISS  ${e.message.split('\n')[0]}`);
  ok = false;
}
for (const r of results) console.log(r);
for (const e of errors) console.log(`error   ${e}`);
await browser.close();
process.exit(ok && errors.length === 0 ? 0 : 1);
