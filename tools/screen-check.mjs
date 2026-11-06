// The full-window view's mapping and its floating windows (pixel-game-4#231), read from the sim on the CPU path with
// the sun and the backdrop off, so the frame on the canvas is the world's cells and nothing else.
// Mapping: steel drawn with the one-cell pencil at a fifth of a cell inside each corner, each edge's middle and the
// middle of the view; the cell that turned to steel in the frame must be the one under the click, worked out here from
// the canvas's box alone (not through screen.js).
// Leaks: on each floating window, a press held half a second on its padding with the hose on, a drag across it and a
// wheel over the materials list; the particle count (which the same press on the view raises), the brush size and the pointer's "inside" must not move.
// node tools/screen-check.mjs [url]   (the CPU path's parameters are added)
import { createRequire } from 'node:module';
const require = createRequire('/Users/robin/Projects/node_modules/');
const { chromium } = require('playwright');

const base = process.argv[2] ?? 'https://pixel-game-4.projects.localhost/';
const url = `${base}${base.includes('?') ? '&' : '?'}gpu=0&light=0&backdrop=0`;
// A fifth of a cell in from an edge: inside the cell whatever the rounding of the pointer's position.
const IN_CELL = 0.2;
const browser = await chromium.launch({ channel: 'chromium', args: ['--ignore-certificate-errors'] });
let ok = true;
for (const [W, H] of [[1920, 1080], [2560, 1080], [1366, 768]]) {
  const page = await browser.newPage({ viewport: { width: W, height: H }, ignoreHTTPSErrors: true });
  const errors = [];
  page.on('pageerror', (e) => errors.push(e.message));
  await page.goto(url);
  await page.waitForSelector('.pane canvas:not(.over)', { timeout: 15000 });
  await page.waitForFunction(() => !document.getElementById('status').textContent.startsWith('loading'), null, { timeout: 30000 });
  await page.waitForTimeout(500);
  const fails = [];
  // The frame as drawn: the CPU canvas holds the world's view one cell a pixel.
  const frame = () => page.evaluate(() => {
    const c = document.querySelector('.pane canvas:not(.over)');
    return [...c.getContext('2d').getImageData(0, 0, c.width, c.height).data];
  });
  const geo = await page.evaluate(() => { const c = document.querySelector('.pane canvas:not(.over)'); const r = c.getBoundingClientRect(); return { w: c.width, h: c.height, l: r.left, t: r.top, rw: r.width, rh: r.height }; });
  const k = geo.rw / geo.w;
  // The pencil, steel (a solid stays where it is drawn), the smallest size.
  await page.keyboard.press('KeyB');
  await page.locator('#palette button', { hasText: /^steel$/ }).click();
  await page.evaluate(() => { const s = document.getElementById('brush'); s.selectedIndex = 0; s.dispatchEvent(new Event('change')); });
  const brush = Number(await page.evaluate(() => document.getElementById('brush').value));
  const lo = IN_CELL * k;
  const points = {
    'top-left': [geo.l + lo, geo.t + lo], top: [geo.l + geo.rw / 2, geo.t + lo], 'top-right': [geo.l + geo.rw - lo, geo.t + lo],
    left: [geo.l + lo, geo.t + geo.rh / 2], middle: [geo.l + geo.rw / 2, geo.t + geo.rh / 2], right: [geo.l + geo.rw - lo, geo.t + geo.rh / 2],
    'bottom-left': [geo.l + lo, geo.t + geo.rh - lo], bottom: [geo.l + geo.rw / 2, geo.t + geo.rh - lo], 'bottom-right': [geo.l + geo.rw - lo, geo.t + geo.rh - lo],
  };
  // The windows float over the view's edges at some sizes, and rightly take a click there: out of the way while the
  // mapping is measured, back for the leaks.
  await page.addStyleTag({ content: 'body.hide-wins :is(#tools, header, footer){visibility:hidden}' });
  await page.evaluate(() => document.body.classList.add('hide-wins'));
  const rows = [];
  for (const [name, [x, y]] of Object.entries(points)) {
    const want = [Math.floor((x - geo.l) / k), Math.floor((y - geo.t) / k)];
    const a = await frame();
    await page.mouse.move(x, y);
    await page.mouse.down();
    await page.waitForTimeout(120);
    await page.mouse.up();
    await page.waitForTimeout(250);
    const b = await frame();
    const got = [];
    for (let i = 0; i < a.length; i += 4) if (a[i] !== b[i] || a[i + 1] !== b[i + 1] || a[i + 2] !== b[i + 2]) got.push([(i / 4) % geo.w, Math.floor(i / 4 / geo.w)]);
    // The smallest pencil is `brush` cells across: the cell under the click among those drawn, none further off.
    const hit = got.some(([gx, gy]) => gx === want[0] && gy === want[1]) && got.every(([gx, gy]) => Math.abs(gx - want[0]) < brush && Math.abs(gy - want[1]) < brush);
    rows.push(`${name} ${want.join(',')} (${got.length})${hit ? '' : ` got ${got.slice(0, 4).map((p) => p.join(',')).join(' ') || 'nothing'}${got.length > 4 ? ` +${got.length - 4}` : ''}`}`);
    if (!hit) fails.push(`${name}: wanted cell ${want.join(',')}, ${got.length} changed`);
  }
  await page.evaluate(() => document.body.classList.remove('hide-wins'));
  // Leaks: the hose with water, a press on each window's padding and a drag across it.
  await page.keyboard.press('KeyQ');
  await page.locator('#palette button', { hasText: /^water$/ }).click();
  const state = () => page.evaluate(() => ({ n: Number((document.getElementById('label').textContent.match(/(\d+) particles/) ?? [])[1]), brush: document.getElementById('brush').value, inside: globalThis.jpDebug.pad().pointer.inside, down: globalThis.jpDebug.pad().pointer.down }));
  // The control: the same press on the view pours.
  const c0 = await state();
  await page.mouse.move(geo.l + geo.rw / 2, geo.t + geo.rh / 3);
  await page.mouse.down();
  await page.waitForTimeout(500);
  await page.mouse.up();
  await page.waitForTimeout(200);
  const c1 = await state();
  if (!(c1.n > c0.n)) fails.push(`a press on the view poured nothing (${c0.n}->${c1.n}): the leak test measures nothing`);
  const leaks = [`view ${c0.n}->${c1.n}`];
  // The material editor's window too, opened over the view's left side (materials.js), and closed after.
  for (const sel of ['#tool-win', '#mat-win', '#hint-win', 'footer', '#ed-win']) {
    if (sel === '#ed-win') await page.locator('#mat-all').click();
    const r = await page.locator(sel).boundingBox();
    if (!r) { fails.push(`${sel} not shown`); continue; }
    const before = await state();
    // The padding: two pixels in from the left edge, half way down.
    const px = r.x + 2, py = r.y + r.height / 2;
    await page.mouse.move(px, py);
    await page.mouse.down();
    await page.mouse.move(px + r.width / 2, py + 3, { steps: 5 });
    await page.waitForTimeout(500);
    const held = await state();
    await page.mouse.move(r.x + r.width + 400, r.y + r.height + 200);
    await page.mouse.move(px, py);
    await page.mouse.up();
    await page.waitForTimeout(200);
    const after = await state();
    // Poured water settles and a few particles leave by the top or come back (a count moved by 2 either way with no
    // press at 1366 x 768): a leak is the view taking the press or the pointer, or a rise of a hose row (the brush's
    // width a tick; the half-second press on the view pours 30 of them).
    const leak = held.down || held.inside || after.n - before.n >= Number(before.brush) || after.brush !== before.brush;
    leaks.push(`${sel} ${before.n}->${after.n}${held.inside ? ' inside' : ''}${held.down ? ' down' : ''}${leak ? ' LEAK' : ''}`);
    if (leak) fails.push(`${sel} let the pointer through (${before.n}->${after.n} particles, inside ${held.inside}, down ${held.down})`);
    if (sel === '#ed-win') await page.locator('#ed-close').click();
  }
  // A wheel over the materials list scrolls it and leaves the brush alone.
  const pal = await page.locator('#palette').boundingBox();
  const b0 = await state();
  const s0 = await page.evaluate(() => document.getElementById('palette').scrollTop);
  await page.mouse.move(pal.x + pal.width / 2, pal.y + pal.height / 2);
  // Up, since picking steel scrolled the list down to it.
  await page.mouse.wheel(0, -300);
  await page.waitForTimeout(300);
  const b1 = await state();
  const s1 = await page.evaluate(() => document.getElementById('palette').scrollTop);
  if (b1.brush !== b0.brush) fails.push(`the wheel over the materials changed the brush ${b0.brush}->${b1.brush}`);
  if (!(s1 < s0)) fails.push('the wheel did not scroll the materials list');
  fails.push(...errors.map((e) => `pageerror ${e}`));
  console.log(`${W}x${H}  view ${geo.w}x${geo.h} at ${k.toFixed(3)} px a cell, brush ${brush}\n  cells   ${rows.join('  ')}\n  leaks   ${leaks.join('  ')}\n  wheel   list ${s0}->${s1} px, brush ${b0.brush}->${b1.brush}\n  ${fails.length ? 'FAIL ' + fails.join('; ') : 'ok'}`);
  if (fails.length) ok = false;
  await page.close();
}
await browser.close();
process.exit(ok ? 0 : 1);
