// The row of materials by wheel, mouse drag, arrow and finger, and what the page shows at each size: from recorded
// scroll positions. CPU path, no GPU. node tools/front/shelf-trial.mjs [url] [picture folder]
import { createRequire } from 'node:module';
const { chromium } = createRequire('/Users/robin/Projects/node_modules/')('playwright');
const [url = 'https://pixel-game-4.projects.localhost/b/sandbox-front/', out = '/tmp'] = process.argv.slice(2);
const browser = await chromium.launch({ args: ['--ignore-certificate-errors'] });
const stop = setTimeout(() => browser.close(), 100000);
try {
  for (const [name, width, height, touch] of [['desktop', 1440, 900, false], ['laptop', 1280, 720, false], ['phone', 390, 844, true], ['side', 844, 390, true]]) {
    const ctx = await browser.newContext({ viewport: { width, height }, hasTouch: touch, isMobile: touch, deviceScaleFactor: touch ? 2 : 1, ignoreHTTPSErrors: true, reducedMotion: 'reduce' });
    const page = await ctx.newPage(), cdp = await ctx.newCDPSession(page);
    page.on('pageerror', (e) => console.log('ERROR', e.message));
    await page.goto(`${url}?gpu=0`);
    await page.waitForFunction(() => globalThis.jpFront && document.querySelectorAll('#shelf button').length > 5, null, { timeout: 30000 });
    await page.waitForTimeout(600);
    const at = () => page.evaluate(() => { const s = document.getElementById('shelf'); return { x: Math.round(s.scrollLeft), y: Math.round(s.scrollTop), mostX: s.scrollWidth - s.clientWidth, mostY: s.scrollHeight - s.clientHeight, page: Math.round(scrollY), hand: jpFront.state().hand }; });
    const say = async (what) => console.log(`${name.padEnd(8)} ${what.padEnd(22)} ${JSON.stringify(await at())}`);
    await say('start');
    const b = await page.locator('#shelf').boundingBox(), cx = b.x + b.width / 2, cy = b.y + b.height / 2;
    if (!touch) {
      await page.mouse.move(cx, cy); await page.mouse.wheel(0, 240); await page.waitForTimeout(200); await say('wheel 240 down');
      await page.mouse.down(); await page.mouse.move(cx - 100, cy, { steps: 8 }); await page.mouse.up(); await page.waitForTimeout(200); await say('drag 100 left');
      await page.mouse.click(cx, cy); await page.waitForTimeout(100); await say('plain click');
      while (await page.locator('#shelf-more-of').isVisible()) { await page.locator('#shelf-more-of').click(); await page.waitForTimeout(150); }
      await say('arrow to the end');
      await page.screenshot({ path: `${out}/shelf-${name}-end.png` });
      await page.locator('#shelf-less').click(); await page.waitForTimeout(150); await say('arrow back');
    } else {
      const swipe = async (dx, dy, ms, jx = 0, jy = 0) => {
        const n = 10, touchAt = (type, k) => cdp.send('Input.dispatchTouchEvent', { type, touchPoints: type === 'touchEnd' ? [] : [{ x: cx + jx + dx * (k / n - 0.5), y: cy + jy + dy * (k / n - 0.5) }] });
        await touchAt('touchStart', 0);
        for (let k = 1; k <= n; k++) { await page.waitForTimeout(ms / n); await touchAt('touchMove', k); }
        await touchAt('touchEnd');
        await page.waitForTimeout(900);
      };
      const side = name === 'side';
      // Ten swipes begun at ten places, pictures and words alike.
      let was = 0; const moved = [];
      for (let i = 0; i < 10; i++) { const jx = side ? 6 * (i % 5) - 12 : 0, jy = side ? 0 : 5 * (i % 5) - 10; await swipe(side ? 0 : -160, side ? -160 : 0, 250, jx, jy); const q = await at(), v = side ? q.y : q.x; moved.push(v - was); was = v; }
      console.log(`${name.padEnd(8)} ten swipes moved ${moved.join(' ')}`);
      for (const ms of [120, 300, 600]) { await swipe(side ? 0 : -160, side ? -160 : 0, ms); await say(`swipe 160 in ${ms} ms`); }
      await swipe(side ? 0 : 160, side ? 160 : 0, 300); await say('swipe back 160');
    }
    await page.evaluate(() => { document.getElementById('shelf').scrollTo(0, 0); });
    const click = (s) => (touch ? page.locator(s).tap() : page.locator(s).click());
    await click('[data-pick="galinstan"]'); await page.waitForTimeout(300); await page.screenshot({ path: `${out}/shelf-${name}-note.png` });
    await click('[data-pick="wood"]'); await page.waitForTimeout(200); await page.screenshot({ path: `${out}/shelf-${name}-wood.png` });
    await click('#front-scenes'); await page.waitForTimeout(400); await page.screenshot({ path: `${out}/shelf-${name}-scenes.png` });
    await page.evaluate(() => scrollTo(0, 1e6)); await page.waitForTimeout(300); await page.screenshot({ path: `${out}/shelf-${name}-foot.png` });
    const cover = await page.evaluate(() => { const k = document.getElementById('back').getBoundingClientRect(); return [...document.querySelectorAll('#more img')].some((i) => { const r = i.getBoundingClientRect(); return document.elementFromPoint(r.x + 4, r.y + 4) === document.getElementById('back'); }) + ` back at ${Math.round(k.x)},${Math.round(k.y)}`; });
    console.log(`${name.padEnd(8)} Back over a picture: ${cover}; keys shown: ${await page.locator('dl.by-key').isVisible()}`);
    await ctx.close();
  }
} finally { clearTimeout(stop); await browser.close(); }
