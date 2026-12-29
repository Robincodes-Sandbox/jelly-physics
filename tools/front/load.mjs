// How long a phone without WebGPU waits on slow 4G, from recorded times (pixel-game-4#523).
// node tools/front/load.mjs <out.json> [url] [runs]. Slow 4G as in the 29 December audit: 1.44 Mbit/s, 562 ms.
// controls: the buttons are laid out (they may not answer yet). still: a picture of the scene has loaded in the page.
// engine: the loading line has gone, so the box is drawn and answers. Then every file with its start, end and size.
import { createRequire } from 'node:module';
import { writeFileSync } from 'node:fs';
const { chromium } = createRequire('/Users/robin/Projects/node_modules/')('playwright');
const [out, url = 'https://pixel-game-4.projects.localhost/b/sandbox-front/?gpu=0', runs = '1'] = process.argv.slice(2);
const browser = await chromium.launch({ args: ['--ignore-certificate-errors'] });
const stop = setTimeout(() => { console.log('110 s, stopping'); browser.close(); }, 110000), all = [];
try {
  for (let n = 0; n < Number(runs); n++) {
    const ctx = await browser.newContext({ viewport: { width: 390, height: 844 }, hasTouch: true, isMobile: true, deviceScaleFactor: 3, ignoreHTTPSErrors: true });
    const page = await ctx.newPage(), cdp = await ctx.newCDPSession(page);
    await cdp.send('Network.enable'); await cdp.send('Network.setCacheDisabled', { cacheDisabled: true });
    await cdp.send('Network.emulateNetworkConditions', { offline: false, latency: 562, downloadThroughput: 1.44e6 / 8, uploadThroughput: 0.675e6 / 8 });
    await page.addInitScript(() => {
      const t = globalThis.jpLoad = {}, mark = (k) => { t[k] ??= Math.round(performance.now()); };
      const look = () => {
        if (document.querySelector('#acts button')?.offsetWidth) mark('controls');
        for (const i of document.querySelectorAll('.pane img, #opening-still')) if (i.complete && i.naturalWidth && i.offsetWidth) mark('still');
        if (document.getElementById('front') && globalThis.jpFront && !document.getElementById('app-loading')) mark('engine');
        setTimeout(look, 30);
      };
      look();
    });
    await page.goto(url, { waitUntil: 'commit' });
    await page.waitForFunction(() => jpLoad.engine, null, { timeout: 45000 }).catch(() => {});
    const got = await page.evaluate(() => ({ ...jpLoad, paint: Math.round(performance.getEntriesByName('first-contentful-paint')[0]?.startTime ?? -1),
      files: performance.getEntriesByType('resource').map((r) => [Math.round(r.startTime), Math.round(r.responseEnd), r.encodedBodySize, r.name.replace(/.*sandbox-front\//, '')]) }));
    await page.screenshot({ path: out.replace(/\.json$/, `-${n}.png`) });
    all.push(got); const { files, ...times } = got;
    console.log(JSON.stringify(times), files.length, 'files', Math.round(files.reduce((a, f) => a + f[2], 0) / 1024), 'KB');
    await ctx.close();
  }
} finally { clearTimeout(stop); await browser.close(); }
writeFileSync(out, JSON.stringify(all));
