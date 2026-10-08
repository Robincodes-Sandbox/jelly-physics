// Loads a viewer page in headless Chromium on Metal (WebGPU on), pours water for two seconds, and prints the build,
// the path it took, the status line, the label after the pour and any page errors. Non-zero when the page throws, the
// status never leaves loading or the time stands still.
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
page.on('console', (m) => { if (m.type() === 'error') errors.push(m.text()); });
page.on('pageerror', (e) => errors.push(`pageerror ${e.message}`));
let ok = true;
try {
  await page.goto(url);
  await page.waitForSelector('.pane canvas:not(.over)', { timeout: 15000 });
  await page.waitForFunction(() => !document.getElementById('status').textContent.startsWith('loading'), null, { timeout: 30000 });
  const label = () => page.evaluate(() => document.querySelector('.pane .label')?.textContent ?? '');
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
  const build = await page.evaluate(() => fetch('viewer/build.txt', { cache: 'no-store' }).then((r) => r.text()).catch(() => ''));
  const status = await page.evaluate(() => document.getElementById('status').textContent);
  console.log(`url     ${url}\nbuild   ${build.trim()}\nstatus  ${status}\nbefore  ${before}\nafter   ${after}`);
  if (!(t(after) > t(before))) { console.log('time stands still'); ok = false; }
} catch (e) {
  console.log(`failed  ${e.message.split('\n')[0]}`);
  ok = false;
}
for (const e of errors) console.log(`error   ${e}`);
await browser.close();
process.exit(ok && errors.length === 0 ? 0 : 1);
