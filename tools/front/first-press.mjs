// How long from a press to more matter in the world, eight presses each with and without the opening pour, and the
// longest frame meanwhile. node tools/front/first-press.mjs [url]
import { createRequire } from 'node:module';
const { chromium } = createRequire('/Users/robin/Projects/node_modules/')('playwright');
const url = process.argv[2] ?? 'https://pixel-game-4.projects.localhost/b/sandbox-front/';
const browser = await chromium.launch({ channel: 'chromium', args: ['--enable-unsafe-webgpu', '--enable-gpu', '--ignore-gpu-blocklist', '--use-angle=metal', '--ignore-certificate-errors'] });
try {
  for (const [name, width, height] of [['desktop', 1440, 900], ['phone', 390, 844]]) for (const demo of [true, false, true, false]) {
    const ctx = await browser.newContext({ viewport: { width, height }, ignoreHTTPSErrors: true, reducedMotion: demo ? 'no-preference' : 'reduce' });
    const page = await ctx.newPage();
    await page.goto(url);
    await page.waitForFunction(() => globalThis.jpFront?.state().shown && jpFront.state().empty > 0, null, { timeout: 30000 });
    await page.waitForTimeout(1500);
    const got = await page.evaluate(async () => {
      const c = document.querySelector('.pane canvas'), r = c.getBoundingClientRect(), frame = () => new Promise(requestAnimationFrame), out = [];
      const fire = (type, x) => c.dispatchEvent(new PointerEvent(type, { pointerId: 1, pointerType: 'mouse', button: type === 'pointermove' ? -1 : 0, buttons: type === 'pointerup' ? 0 : 1, clientX: x, clientY: r.top + r.height * 0.3, bubbles: true, isPrimary: true }));
      c.setPointerCapture = () => {};
      for (let i = 0; i < 8; i++) {
        const x = r.left + r.width * (0.2 + 0.08 * i), t = performance.now();
        let low = jpDebug.view().particles(), last = t, gap = 0, ms = null;
        fire('pointerdown', x);
        while (performance.now() - t < 1500) { await frame(); const now = performance.now(), n = jpDebug.view().particles(); gap = Math.max(gap, now - last); last = now; if (n > low) { ms = now - t; break; } low = Math.min(low, n); }
        out.push([ms && Math.round(ms), Math.round(gap)]);
        fire('pointerup', x);
        await new Promise((f) => setTimeout(f, 500));
      }
      return out;
    });
    console.log(name, demo ? 'after the pour' : 'no pour       ', got.map(([m, g]) => `${m}/${g}`).join('  '));
    await ctx.close();
  }
} finally { await browser.close(); }
