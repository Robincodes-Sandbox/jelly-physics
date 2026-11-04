// A filmstrip of the viewer's canvas under scripted pours, for judging the look in depth: loads the page, plays the
// plan, and writes each shot, then the shots stacked into one PNG (needs ffmpeg).
// node tools/strip.mjs <url> <out.png> <plan> [crop w:h:x:y]
// The plan is steps split by spaces: `gravel/1/0.3/3` pours gravel on flat 1 (0 the front) at 0.3 of the canvas's
// width for 3 s; `wait/2` waits 2 s; `shot` takes a still; `key/v` presses a key.
import { createRequire } from 'node:module';
import { execFileSync } from 'node:child_process';
const require = createRequire('/Users/robin/Projects/node_modules/');
const { chromium } = require('playwright');

const [url, out, plan, crop] = process.argv.slice(2);
if (!url || !out || !plan) { console.log('node tools/strip.mjs <url> <out.png> <plan> [crop w:h:x:y]'); process.exit(2); }
const browser = await chromium.launch({
  channel: 'chromium',
  args: ['--ignore-certificate-errors', '--enable-unsafe-webgpu', '--enable-gpu', '--ignore-gpu-blocklist', '--use-angle=metal'],
});
let ok = true;
const shots = [];
try {
  const page = await browser.newPage({ viewport: { width: 1400, height: 900 }, ignoreHTTPSErrors: true });
  await page.goto(url);
  const canvas = page.locator('.pane canvas:not(.over)');
  await canvas.waitFor({ timeout: 15000 });
  await page.waitForFunction(() => !document.getElementById('status').textContent.startsWith('loading'), null, { timeout: 30000 });
  const box = await canvas.boundingBox();
  let flat = 0;
  for (const step of plan.split(/\s+/).filter(Boolean)) {
    const [op, ...a] = step.split('/');
    if (op === 'wait') await page.waitForTimeout(Number(a[0]) * 1000);
    else if (op === 'key') await page.keyboard.press(a[0]);
    else if (op === 'shot') {
      const f = out.replace(/\.png$/, `-${shots.length}.png`);
      await canvas.screenshot({ path: f });
      shots.push(f);
      console.log(`${f}  ${await page.evaluate(() => document.getElementById('status').textContent)}`);
    } else {
      // A pour: material, flat, x as a share of the width, seconds.
      const [to, x, secs] = a.map(Number);
      while (flat < to) { await page.keyboard.press('['); flat++; }
      while (flat > to) { await page.keyboard.press(']'); flat--; }
      const b = page.locator('#palette button', { hasText: new RegExp(`^${op}$`) });
      if (await b.count() === 0) throw new Error(`no material ${op}`);
      await b.first().click();
      await page.mouse.move(box.x + box.width * x, box.y + box.height * 0.25);
      await page.mouse.down();
      await page.waitForTimeout(secs * 1000);
      await page.mouse.up();
    }
  }
} catch (e) {
  console.log(`failed  ${e.message.split('\n')[0]}`);
  ok = false;
}
await browser.close();
if (shots.length) {
  const ins = shots.flatMap((f) => ['-i', f]);
  const each = shots.map((_, i) => `[${i}]${crop ? `crop=${crop},` : ''}pad=iw:ih+4:0:0:white[s${i}]`).join(';');
  const stack = shots.length > 1 ? `${shots.map((_, i) => `[s${i}]`).join('')}vstack=${shots.length}` : '[s0]null';
  execFileSync('ffmpeg', ['-loglevel', 'error', '-y', ...ins, '-filter_complex', `${each};${stack}`, out]);
  console.log(out);
}
process.exit(ok ? 0 : 1);
