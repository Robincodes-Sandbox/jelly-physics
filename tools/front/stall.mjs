// node stall.mjs   the slow-computer pause on the public page: two slow frames, three times over, then frame gaps in Twin falls
import { createRequire } from 'node:module';
const { chromium } = createRequire('/Users/robin/Projects/node_modules/')('playwright');
const browser = await chromium.launch({ channel: 'chromium', args: ['--enable-unsafe-webgpu', '--enable-gpu', '--ignore-gpu-blocklist', '--use-angle=metal', '--ignore-certificate-errors'] });
const stop = setTimeout(() => { console.log('stopped after 80 s'); browser.close(); }, 80000);
try {
  const page = await (await browser.newContext({ viewport: { width: 1440, height: 900 }, ignoreHTTPSErrors: true })).newPage();
  const url = 'https://pixel-game-4.projects.localhost/b/sandbox-front/';
  await page.goto(url); await page.waitForTimeout(6000);
  const now = () => page.evaluate(() => ({ play: document.getElementById('pause').getAttribute('aria-pressed'), box: document.getElementById('pause-sign').hidden ? '' : document.getElementById('pause-sign').innerText.replace(/\n+/g, ' / '), ask: document.getElementById('ask').hidden ? '' : document.getElementById('ask').innerText.replace(/\n+/g, ' / '), ticks: jpDebug.view().ticks() }));
  for (let n = 1; n <= 3; n++) {
    await page.evaluate(() => new Promise((done) => { let k = 0; const f = () => { const t = performance.now(); while (performance.now() - t < 620); if (++k < 3) requestAnimationFrame(f); else done(); }; requestAnimationFrame(f); }));
    await page.waitForTimeout(250); console.log('stall', n, 'just after', JSON.stringify(await now()));
    if (n === 3) await page.screenshot({ path: '/tmp/jelly2/stall.png' });
    await page.waitForTimeout(1300); console.log('stall', n, '1.5 s later', JSON.stringify(await now()));
  }
  await page.goto(url + '?setup=@spillway'); 
  const gaps = await page.evaluate(() => new Promise((done) => { const g = []; let last = performance.now(); const t0 = last; const f = (t) => { g.push([Math.round(t - t0), Math.round(t - last)]); last = t; if (t - t0 < 20000) requestAnimationFrame(f); else done(g); }; requestAnimationFrame(f); }));
  const s = gaps.map((x) => x[1]).sort((a, b) => a - b);
  console.log('falls frames', s.length, 'middle', s[s.length >> 1], 'p99', s[Math.floor(s.length * .99)], 'over 100 ms', JSON.stringify(gaps.filter((x) => x[1] > 100)), JSON.stringify(await now()));
} finally { clearTimeout(stop); await browser.close(); }
