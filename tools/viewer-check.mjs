// Loads a viewer page in headless Chromium on Metal (WebGPU on), pours water for two seconds, and prints the build,
// the path it took, the status line, the label after the pour and any page errors, WebGPU validation errors included. Non-zero when the page throws, the
// status never leaves loading, the time stands still or the keys do not pick: 2 sand, shift+5 crude, B the pencil,
// alt+1 concrete, 1 water (the hose back), alt+1 concrete (the pencil again on the GPU path), E the eraser, Q the hose back, 1 water. Keys go by event.code, so shift+1 is Digit1 whatever the
// layout prints.
// node tools/viewer-check.mjs [url]
import { createRequire } from 'node:module';
const require = createRequire('/Users/robin/Projects/node_modules/');
const { chromium } = require('playwright');

const url = process.argv[2] ?? 'https://pixel-game-4.projects.localhost/';
const browser = await chromium.launch({
  channel: 'chromium',
  args: ['--ignore-certificate-errors', '--enable-unsafe-webgpu', '--enable-gpu', '--ignore-gpu-blocklist', '--use-angle=metal'],
});
const page = await browser.newPage({ viewport: { width: 1400, height: 900 }, ignoreHTTPSErrors: true });
const errors = [];
// Chrome reports a WebGPU validation error as a warning, and the page carries on without the pipeline: an eleventh
// storage buffer in mg and cg passed this check on 4 Nov 2026 with the solve dead in the browser (ADR 0035).
const webgpuInvalid = /While (validating|calling) \[|\[Invalid |exceeds the maximum per-stage limit/;
page.on('console', (m) => { if (m.type() === 'error' || (m.type() === 'warning' && webgpuInvalid.test(m.text()))) errors.push(m.text().split('\n')[0]); });
page.on('pageerror', (e) => errors.push(`pageerror ${e.message}`));
let ok = true;
try {
  await page.addInitScript(()=>localStorage.setItem('jp.intro.hide','1'));
  await page.goto(url);
  await page.waitForSelector('.pane canvas:not(.over)', { timeout: 15000 });
  await page.waitForFunction(() => !document.getElementById('status').textContent.startsWith('loading'), null, { timeout: 30000 });
  const label = () => page.evaluate(() => document.getElementById('label')?.textContent ?? '');
  const t = (s) => Number((s.match(/t ([\d.]+) s/) ?? [])[1]);
  const before = await label();
  const box = await page.locator('.pane canvas:not(.over)').boundingBox();
  await page.locator('#palette button', { hasText: /^water$/ }).click();
  await page.mouse.move(box.x + box.width * 0.5, box.y + box.height * 0.3);
  await page.mouse.down();
  await page.waitForTimeout(2000);
  await page.mouse.up();
  await page.waitForTimeout(1000);
  const after = await label();
  const build = await page.evaluate(() => fetch('viewer/build.txt', { cache: 'no-store' }).then((r) => r.text()).then((t) => (/<!doctype/i.test(t) ? '(none: the server answered with the page)' : t)).catch(() => ''));
  const status = await page.evaluate(() => document.getElementById('status').textContent);
  console.log(`url     ${url}\nbuild   ${build.trim()}\nstatus  ${status}\nbefore  ${before}\nafter   ${after}`);
  // Without ?gpu=0 the page should be on WebGPU; a fall back to the CPU names why in the status line.
  if (!/[?&]gpu=0/.test(url) && /not webgpu/.test(status)) { console.log('gpu     fell back to the CPU'); ok = false; }
  if (!(t(after) > t(before))) { console.log('time stands still'); ok = false; }
  const picked = () => page.evaluate(() => [document.getElementById('picked').textContent, document.querySelector('#tools .modes .on')?.id]);
  // Simple mode and the GPU path switch to the pencil for solids. Full mode on CPU can drop solids (ADR 0036).
  const cpu = (await page.evaluate(() => document.getElementById('status').textContent)).includes('cpu wasm');
  const simple = await page.evaluate(() => document.body.classList.contains('simple'));
  const keys = [];
  for (const [key, want] of [['Digit2', 'sand,m-drop'], ['Shift+Digit5', 'crude,m-drop'], ['KeyB', ',m-draw'], ['Alt+Digit1', 'concrete,m-draw'], ['Digit1', 'water,m-drop'], ['Alt+Digit1', cpu && !simple ? 'concrete,m-drop' : 'concrete,m-draw'], ['KeyE', ',m-erase'], ['KeyQ', ',m-drop'], ['Digit1', 'water,m-drop']]) {
    await page.keyboard.press(key);
    await page.waitForTimeout(100);
    const got = (await picked()).join(',');
    const pass = want.startsWith(',') ? got.endsWith(want) : got === want;
    keys.push(`${key} ${got}${pass ? '' : ' (wanted ' + want + ')'}`);
    if (!pass) ok = false;
  }
  console.log(`keys    ${keys.join('  ')}`);
  // Every brush is round (pixel-game-4#68): no shape buttons, and O does nothing.
  await page.keyboard.press('KeyB');
  const before2 = await picked();
  await page.keyboard.press('KeyO');
  const round = await page.evaluate(() => !document.getElementById('shapes') && !document.getElementById('s-square'));
  const same = (await picked()).join(',') === before2.join(',');
  console.log(`brush   ${round && same ? 'round only, O does nothing' : 'shape buttons or O still there'}`);
  if (!round || !same) ok = false;
  await page.keyboard.press('KeyQ');
  // Right turns the hose clockwise on screen (pixel-game-4#87): from straight down (0) towards the left, negative aim.
  const aim = () => page.evaluate(() => jpDebug.pad().aim);
  const a0 = await aim();
  await page.keyboard.press('ArrowRight');
  const a1 = await aim();
  await page.keyboard.press('ArrowLeft');
  console.log(`aim     right ${a1 < a0 ? 'turns clockwise' : 'turns anticlockwise'} (${a0.toFixed(3)} -> ${a1.toFixed(3)})`);
  if (!(a1 < a0)) ok = false;
} catch (e) {
  console.log(`failed  ${e.message.split('\n')[0]}`);
  ok = false;
}
for (const e of errors) console.log(`error   ${e}`);
await browser.close();
process.exit(ok && errors.length === 0 ? 0 : 1);
