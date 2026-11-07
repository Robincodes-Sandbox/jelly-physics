// Twin Peaks mode (pixel-game-4#204): loads <base>?twinpeaks in headless Chromium on Metal and checks that the palette
// is the four places in order (creamed corn shown as garmonbozia, engine oil in oil's place, purple sea),
// digits 1 to 4 pick them , the right-button menu offers only them, Start
// offers only its own scenarios, the backdrop is the lodge where the build has it, and the normal game's stored
// settings ('jp.prefs') are left as they were while the mode writes its own. Then the plain <base> to see the normal
// palette still has its places. It pours creamed corn for 2 s first, as viewer-check pours water (which this palette
// does not have, so viewer-check itself cannot run here). Non-zero on any miss or page error.
// node tools/twinpeaks-check.mjs [base]
import { createRequire } from 'node:module';
const require = createRequire('/Users/robin/Projects/node_modules/');
const { chromium } = require('playwright');

const base = process.argv[2] ?? 'https://pixel-game-4.projects.localhost/';
const browser = await chromium.launch({
  channel: 'chromium',
  args: ['--ignore-certificate-errors', '--enable-unsafe-webgpu', '--enable-gpu', '--ignore-gpu-blocklist', '--use-angle=metal'],
});
const errors = [];
let ok = true;
const say = (k, v, pass) => { console.log(`${k.padEnd(9)}${v}${pass ? '' : '  MISS'}`); if (!pass) ok = false; };
const SENTINEL = JSON.stringify({ v: 1, mode: 'drop', picked: { drop: 'honey' }, start: 'pool', keys: {} });
async function open(url) {
  const ctx = await browser.newContext({ viewport: { width: 1400, height: 900 }, ignoreHTTPSErrors: true });
  await ctx.addInitScript((s) => { if (!sessionStorage.getItem('tp-set')) { localStorage.setItem('jp.prefs', s); sessionStorage.setItem('tp-set', '1'); } }, SENTINEL);
  const page = await ctx.newPage();
  page.on('pageerror', (e) => errors.push(`pageerror ${e.message}`));
  page.on('console', (m) => { if (m.type() === 'error') errors.push(m.text().split('\n')[0]); });
  await page.goto(url);
  await page.waitForSelector('.pane canvas:not(.over)', { timeout: 15000 });
  await page.waitForFunction(() => !document.getElementById('status').textContent.startsWith('loading'), null, { timeout: 30000 });
  return page;
}
const names = (page) => page.evaluate(() => [...document.querySelectorAll('#palette button')].map((b) => [b.textContent, b.querySelector('.tx')?.dataset.n, b.disabled]));
try {
  const page = await open(`${base}?twinpeaks`);
  const got = await names(page);
  say('palette', got.map(([n, s]) => (n === s ? n : `${n} as ${s}`)).join(', '), got.map(([n]) => n).join() === 'creamed corn,engine oil,coffee,steam,purple sea' && got[0][1] === 'garmonbozia' && got[3][1] === 'steam' && got[4][1] === 'purple sea' && got[1][1] === 'scorched engine oil' && got[2][1] === 'coffee (black)');
  const picked = () => page.evaluate(() => [document.getElementById('picked').textContent, document.querySelector('#tools .modes .on')?.id].join(','));
  const keys = [];
  for (const [key, want] of [['Digit1', 'garmonbozia,m-drop'], ['Digit2', 'scorched engine oil,m-drop'], ['Digit3', 'coffee (black),m-drop'], ['Digit4', 'steam,m-drop'], ['Digit5', 'purple sea,m-drop'], ['Digit1', 'garmonbozia,m-drop']]) {
    await page.keyboard.press(key);
    await page.waitForTimeout(100);
    const g = await picked();
    keys.push(`${key} ${g}`);
    if (g !== want) { ok = false; keys.push(`(wanted ${want})`); }
  }
  console.log(`keys     ${keys.join('  ')}`);
  // The name card (#212) shows the last pick's display name, never takes the pointer.
  const card = await page.evaluate(() => { const e = document.querySelector('.namecard'); return e ? [e.textContent, getComputedStyle(e).opacity, getComputedStyle(e).pointerEvents] : []; });
  say('card', card.join(', '), card[0] === 'garmonbozia' && +card[1] > 0.5 && card[2] === 'none');
  const box = await page.locator('.pane canvas:not(.over)').boundingBox();
  // The stock viewer-check's pour, with what this palette has: 2 s of creamed corn, the time and the particles moving.
  const label = () => page.evaluate(() => document.getElementById('label')?.textContent ?? '');
  const num = (s, re) => Number((s.match(re) ?? [])[1]);
  const l0 = await label();
  await page.keyboard.press('Digit1');
  await page.mouse.move(box.x + box.width * 0.5, box.y + box.height * 0.3);
  await page.mouse.down();
  await page.waitForTimeout(2000);
  await page.mouse.up();
  await page.waitForTimeout(1000);
  const l1 = await label();
  const status = await page.evaluate(() => document.getElementById('status').textContent);
  say('status', status, !/not webgpu/.test(status));
  say('pour', `${l0}  ->  ${l1}`, num(l1, /t ([\d.]+) s/) > num(l0, /t ([\d.]+) s/) && num(l1, /(\d+) particles/) > 0);
  // Steam (#252) pours as a gas into the air: the pointer held down for 1.5 s makes no particles (the corn's stay).
  await page.keyboard.press('Digit4');
  await page.mouse.move(box.x + box.width * 0.3, box.y + box.height * 0.3);
  await page.mouse.down();
  await page.waitForTimeout(1500);
  await page.mouse.up();
  const l2 = await label();
  say('steam', `${l1}  ->  ${l2}`, num(l2, /t ([\d.]+) s/) > num(l1, /t ([\d.]+) s/) && num(l2, /(\d+) particles/) <= num(l1, /(\d+) particles/));
  await page.mouse.click(box.x + box.width * 0.5, box.y + box.height * 0.5, { button: 'right' });
  await page.waitForTimeout(200);
  const ring = await page.evaluate(() => [...document.querySelectorAll('svg text')].map((t) => t.textContent));
  await page.keyboard.press('Escape');
  const items = ring.filter((t) => t && !/^[⇧⌥]?[0-9QBEHX]$/.test(t) && !['hose', 'drop', 'draw', 'erase', 'heat'].includes(t));
  say('radial', items.join(', '), items.join() === 'garmonbozia,scorched engine oil,coffee (black),steam,purple sea');
  const starts = await page.evaluate(() => [...document.getElementById('start').options].map((o) => o.value));
  say('starts', starts.join(', '), starts.join() === 'empty,a pot of coffee,oil on coffee,the purple sea');
  const bkd = await page.evaluate(() => document.querySelector('#bkd .nm, #bkd button')?.textContent ?? '');
  const lodge = await page.evaluate(() => import('./viewer/backdrop.js').then((m) => [m.current(), m.NAMES.includes('lodgeiso')]));
  say('backdrop', `${lodge[0]} (shown ${bkd.trim()})`, lodge[1] ? lodge[0] === 'lodgeiso' : true);
  await page.waitForTimeout(800);
  const store = await page.evaluate(() => [localStorage.getItem('jp.prefs'), localStorage.getItem('jp.prefs.twinpeaks')]);
  say('prefs', `jp.prefs ${store[0] === SENTINEL ? 'untouched' : 'CHANGED'}; jp.prefs.twinpeaks ${store[1] ? `picked ${JSON.stringify(JSON.parse(store[1]).picked)}` : 'missing'}`, store[0] === SENTINEL && !!store[1]);
  await page.context().close();

  // The purple sea backdrop (#252) beside the lodge: picked by the URL, drawn dark, with one still for the look.
  const sea = await open(`${base}?twinpeaks&backdrop=purplesea`);
  const seaName = await sea.evaluate(() => import('./viewer/backdrop.js').then((m) => [m.current(), m.NAMES.includes('lodgeiso'), m.NAMES.includes('purplesea')]));
  say('sea', `${seaName[0]}, lodge still listed ${seaName[1]}`, seaName[0] === 'purplesea' && seaName[1] && seaName[2]);
  await sea.waitForTimeout(1500);
  if (process.env.STILLS) await sea.screenshot({ path: `${process.env.STILLS}/purplesea.png` });
  await sea.context().close();

  // Hot steam shimmer (#252): a pot of coffee, key 4 held for 3 s over it, one still while the plume is up.
  const kt = await open(`${base}?twinpeaks`);
  await kt.evaluate(() => { const e = document.getElementById('start'); e.value = 'a pot of coffee'; e.dispatchEvent(new Event('change', { bubbles: true })); });
  await kt.waitForTimeout(2500);
  const kc = await kt.locator('.pane canvas:not(.over)').first().boundingBox();
  await kt.keyboard.press('Digit4');
  await kt.mouse.move(kc.x + kc.width * 0.5, kc.y + kc.height * 0.55);
  await kt.mouse.down();
  await kt.waitForTimeout(3000);
  if (process.env.STILLS) await kt.screenshot({ path: `${process.env.STILLS}/steam-plume.png` });
  await kt.mouse.up();
  await kt.context().close();

  const plain = await open(base);
  const normal = (await names(plain)).map(([n]) => n);
  say('plain', `${normal.length} places: ${normal.slice(0, 5).join(', ')} ...`, normal[0] === 'water' && !normal.includes('creamed corn') && !normal.includes('coffee'));
  const pstarts = await plain.evaluate(() => [...document.getElementById('start').options].map((o) => o.value));
  say('pstarts', pstarts.join(', '), pstarts.includes('pool') && !pstarts.includes('oil on coffee'));
  await plain.keyboard.press('Digit2');
  await plain.waitForTimeout(100);
  const pcard = await plain.evaluate(() => !!document.querySelector('.namecard'));
  say('pcard', pcard ? 'a name card' : 'no name card', !pcard);
  await plain.context().close();
} catch (e) {
  console.log(`failed   ${e.message.split('\n')[0]}`);
  ok = false;
}
for (const e of errors) console.log(`error    ${e}`);
await browser.close();
process.exit(ok && errors.length === 0 ? 0 : 1);
