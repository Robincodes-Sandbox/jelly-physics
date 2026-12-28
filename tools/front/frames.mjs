// Frame times, the live page and this one turn about, on the same scene with the same pour.
// node tools/front/frames.mjs <old url> <new url> [out.json]
import { createRequire } from 'node:module';
import { writeFileSync } from 'node:fs';
import { loadavg } from 'node:os';
const { chromium } = createRequire('/Users/robin/Projects/node_modules/')('playwright');
const [oldUrl, newUrl, out = 'target/front/frames.json'] = process.argv.slice(2);
const rows = [];
const browser = await chromium.launch({ channel: 'chromium', args: ['--enable-unsafe-webgpu', '--enable-gpu', '--ignore-gpu-blocklist', '--use-angle=metal', '--ignore-certificate-errors'] });
try {
  for (const [size, width, height, touch] of [['desktop', 1440, 900, false], ['phone', 390, 844, true]]) for (const which of ['old', 'new', 'old', 'new']) {
    const ctx = await browser.newContext({ viewport: { width, height }, hasTouch: touch, isMobile: touch, deviceScaleFactor: touch ? 2 : 1, ignoreHTTPSErrors: true });
    const page = await ctx.newPage(), cdp = await ctx.newCDPSession(page);
    await page.goto(`${which === 'old' ? oldUrl : newUrl}?setup=@rotors`);
    await page.waitForFunction(() => globalThis.jpDebug?.view()?.particles() > 100, null, { timeout: 25000 }).catch(() => {});
    await page.keyboard.press('Escape');
    await page.waitForTimeout(1500);
    const r = await page.evaluate(() => { const b = document.querySelector('.pane canvas').getBoundingClientRect(); return [b.x + b.width / 2, b.y + b.height * 0.3]; });
    const n0 = await page.evaluate(() => jpDebug.view().particles()), load = loadavg()[0];
    if (touch) await cdp.send('Input.dispatchTouchEvent', { type: 'touchStart', touchPoints: [{ x: r[0], y: r[1], id: 0 }] }); else { await page.mouse.move(...r); await page.mouse.down(); }
    const f = await page.evaluate(async () => {
      const d = [], t0 = performance.now(), s0 = jpDebug.view().seconds(); let last = t0;
      while (last - t0 < 5000) { const t = await new Promise(requestAnimationFrame); if (t > last) d.push(t - last); last = Math.max(last, t); }
      d.sort((a, b) => a - b); const q = (p) => +d[Math.min(d.length - 1, Math.floor(p * d.length))].toFixed(1);
      return { frames: d.length, p50: q(0.5), p95: q(0.95), p99: q(0.99), simShare: +((jpDebug.view().seconds() - s0) / ((last - t0) / 1000)).toFixed(2), px: [document.querySelector('.pane canvas').width, document.querySelector('.pane canvas').height] };
    });
    rows.push({ size, which, load: +load.toFixed(1), n0, n1: await page.evaluate(() => jpDebug.view().particles()), ...f });
    console.log(JSON.stringify(rows.at(-1)));
    await ctx.close();
  }
} finally { await browser.close(); }
writeFileSync(out, JSON.stringify(rows, null, 1));
