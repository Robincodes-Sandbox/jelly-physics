// The Twin Peaks wave maker in the browser (pixel-game-4#252): opens ?twinpeaks&backdrop=purplesea on the start "the
// purple sea", reads the paddle's x from the view's body trace every 100 ms for 6 s (data: it should run a sine of 6 px
// either way, period 2.5 s), and takes stills at the default size and at 2560 x 1440 for the eye. Stills go to
// $STILLS (default /tmp). Non-zero when the paddle does not move as its path says or the page errors.
// node tools/twinpeaks-sea.mjs [base]
import { createRequire } from 'node:module';
const require = createRequire('/Users/robin/Projects/node_modules/');
const { chromium } = require('playwright');

const base = process.argv[2] ?? 'https://pixel-game-4.projects.localhost/';
const out = process.env.STILLS ?? '/tmp';
const browser = await chromium.launch({
  channel: 'chromium',
  args: ['--ignore-certificate-errors', '--enable-unsafe-webgpu', '--enable-gpu', '--ignore-gpu-blocklist', '--use-angle=metal'],
});
const errors = [];
let ok = true;
async function open(w, h) {
  const ctx = await browser.newContext({ viewport: { width: w, height: h }, ignoreHTTPSErrors: true });
  const page = await ctx.newPage();
  page.on('pageerror', (e) => errors.push(`pageerror ${e.message}`));
  page.on('console', (m) => { if (m.type() === 'error') errors.push(m.text().split('\n')[0]); });
  await page.goto(`${base}?twinpeaks&backdrop=purplesea`);
  await page.waitForSelector('.pane canvas:not(.over)', { timeout: 15000 });
  await page.waitForFunction(() => !document.getElementById('status').textContent.startsWith('loading'), null, { timeout: 30000 });
  await page.evaluate(() => { const e = document.getElementById('start'); e.value = 'the purple sea'; e.dispatchEvent(new Event('change', { bubbles: true })); });
  await page.waitForTimeout(1000);
  return page;
}
try {
  const page = await open(1400, 900);
  const t0 = Date.now();
  const series = [];
  while (Date.now() - t0 < 6000) {
    const tr = await page.evaluate(() => jpDebug.view()?.body_trace() ?? '');
    const b = tr.split('\n').find((l) => l.startsWith('body '))?.split(' ');
    if (b) series.push([Date.now() - t0, Number(b[2]), Number(b[4])]);
    await page.waitForTimeout(100);
  }
  const xs = series.map((r) => r[1]);
  const span = Math.max(...xs) - Math.min(...xs);
  console.log(`paddle   ${series.length} samples in 6 s, x from ${Math.min(...xs).toFixed(1)} to ${Math.max(...xs).toFixed(1)} px (span ${span.toFixed(1)}, want 12), peak speed ${Math.max(...series.map((r) => Math.abs(r[2]))).toFixed(2)} m/s (want 0.23)${span > 11 && span < 13 ? '' : '  MISS'}`);
  if (!(span > 11 && span < 13)) ok = false;
  await page.waitForTimeout(2000);
  await page.screenshot({ path: `${out}/purplesea-swell.png` });
  await page.context().close();
  const big = await open(2560, 1440);
  await big.waitForTimeout(9000);
  await big.screenshot({ path: `${out}/purplesea-swell-full.png` });
  await big.context().close();
} catch (e) {
  console.log(`failed   ${e.message.split('\n')[0]}`);
  ok = false;
}
for (const e of errors) console.log(`error    ${e}`);
await browser.close();
process.exit(ok && errors.length === 0 ? 0 : 1);
