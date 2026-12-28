// The size controls against each other on a 390 x 844 phone: strokes needed to reach a size, and how far a 4 px slip
// on lifting throws it. A stroke starts at the control's middle (the pad) or anywhere (the wedge) and ends 12 px
// short of the screen's edge. node tools/front/size-trial.mjs [url]
import { createRequire } from 'node:module';
const { chromium } = createRequire('/Users/robin/Projects/node_modules/')('playwright');
const base = process.argv[2] ?? 'https://pixel-game-4.projects.localhost/b/sandbox-front/';
const browser = await chromium.launch({ channel: 'chromium', args: ['--disable-gpu', '--ignore-certificate-errors'] });
try {
  for (const kind of ['wedge', 'pad', 'pinch']) {
    const ctx = await browser.newContext({ viewport: { width: 390, height: 844 }, hasTouch: true, isMobile: true, ignoreHTTPSErrors: true });
    const page = await ctx.newPage(), cdp = await ctx.newCDPSession(page);
    await page.goto(`${base}?gpu=0${kind === 'pad' ? '&size=pad' : ''}`);
    await page.waitForFunction(() => globalThis.jpFront && jpDebug.pad().material);
    await page.waitForTimeout(500);
    const box = await page.locator('#size-wedge').boundingBox();
    const send = (type, pts) => cdp.send('Input.dispatchTouchEvent', { type, touchPoints: pts.map(([x, y], id) => ({ x, y, id })) });
    const size = () => page.evaluate(() => jpFront.state().size);
    for (const [from, to] of [[12, 48], [12, 4], [4, 64], [20, 24]]) {
      await page.evaluate((v) => jpFront.size(v), from);
      let strokes = 0, slip = 0;
      while (strokes < 6 && Math.abs(Math.log((await size()) / to)) > 0.12) {
        strokes++;
        const up = (await size()) < to, y = box.y + box.height / 2, cx = box.x + box.width / 2;
        const at = kind === 'pinch' ? (d) => [[195 - d, 400], [195 + d, 400]] : (d) => [[d, y]];
        let d = kind === 'wedge' ? box.x + 10 : kind === 'pad' ? cx : up ? 50 : 150;
        const first = at(d);
        await send('touchStart', [first[0]]); if (first[1]) await send('touchStart', first);
        const by = kind === 'wedge' ? 1 : up ? 1 : -1, end = kind === 'pinch' ? (up ? 183 : 25) : up || kind === 'wedge' ? 378 : 12;
        while (d !== end && ((await size()) < to) === (kind === 'wedge' ? true : up)) { d += by; await send('touchMove', at(d)); }
        await page.waitForTimeout(60); const s = await size(); await send('touchMove', at(d + 4 * by)); await page.waitForTimeout(60); slip = Math.abs((await size()) / s - 1); await send('touchMove', at(d)); await send('touchEnd', []);
        await page.waitForTimeout(60);
      }
      console.log(kind, `${from} to ${to}: ${strokes} strokes, ends ${(await size()).toFixed(1)}, a 4 px slip ${Math.round(slip * 100)}%`);
    }
    await ctx.close();
  }
} finally { await browser.close(); }
