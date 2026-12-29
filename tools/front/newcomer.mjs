// node newcomer.mjs <desktop|phone|phone-side> <outfolder> '<json list of steps>' [url]   every call opens the page afresh
// steps: ["look","name"] picture | ["wait",ms] | ["press",x,y,ms] hold | ["drag",x1,y1,x2,y2,ms] | ["tap",x,y] | ["tapword","Word"]
//        ["trace",[[x,y],[x,y],...],ms] press, follow the points, let go
//        ["spread",x,y,from,to] two fingers | ["scroll",px] | ["key","a"] | ["hover",x,y]     x,y in the picture's own pixels
import { createRequire } from 'node:module';
import { mkdirSync } from 'node:fs';
const { chromium } = createRequire('/Users/robin/Projects/node_modules/')('playwright');
const [kind, out, json, url = 'https://pixel-game-4.projects.localhost/b/sandbox-front/'] = process.argv.slice(2), steps = JSON.parse(json);
const [width, height, touch] = { desktop: [1440, 900, false], phone: [390, 844, true], 'phone-side': [844, 390, true] }[kind];
mkdirSync(out, { recursive: true });
const browser = await chromium.launch({ channel: 'chromium', args: ['--enable-unsafe-webgpu', '--enable-gpu', '--ignore-gpu-blocklist', '--use-angle=metal', '--ignore-certificate-errors'] });
const stop = setTimeout(() => { console.log('stopped after 110 s'); browser.close(); }, 110000);
try {
  const ctx = await browser.newContext({ viewport: { width, height }, hasTouch: touch, isMobile: touch, deviceScaleFactor: 1, ignoreHTTPSErrors: true });
  const page = await ctx.newPage(), cdp = await ctx.newCDPSession(page);
  const T = (type, pts) => cdp.send('Input.dispatchTouchEvent', { type, touchPoints: pts.map(([x, y], id) => ({ x, y, id })) });
  const W = (ms) => page.waitForTimeout(ms);
  await page.goto(url, { waitUntil: 'load' });
  for (const [what, a, b, c, d, e] of steps) try {
    if (what === 'look') await page.screenshot({ path: `${out}/${a}.png` });
    else if (what === 'wait') await W(a);
    else if (what === 'press' || what === 'tap') { const ms = what === 'tap' ? 60 : c; if (touch) { await T('touchStart', [[a, b]]); await W(ms); await T('touchEnd', []); } else { await page.mouse.move(a, b); await page.mouse.down(); await W(ms); await page.mouse.up(); } }
    else if (what === 'drag') { const n = Math.max(8, Math.round((e ?? 800) / 30)); if (touch) await T('touchStart', [[a, b]]); else { await page.mouse.move(a, b); await page.mouse.down(); } for (let i = 1; i <= n; i++) { const x = a + (c - a) * i / n, y = b + (d - b) * i / n; if (touch) await T('touchMove', [[x, y]]); else await page.mouse.move(x, y); await W(30); } if (touch) await T('touchEnd', []); else await page.mouse.up(); }
    else if (what === 'trace') { const pts = a.map(([x, y]) => [x, y]), n = pts.length, ms = (b ?? 1200) / n; if (touch) await T('touchStart', [pts[0]]); else { await page.mouse.move(...pts[0]); await page.mouse.down(); } for (let i = 1; i < n; i++) for (let k = 1; k <= 4; k++) { const q = [0, 1].map((j) => pts[i - 1][j] + (pts[i][j] - pts[i - 1][j]) * k / 4); if (touch) await T('touchMove', [q]); else await page.mouse.move(...q); await W(ms / 4); } if (touch) await T('touchEnd', []); else await page.mouse.up(); }
    else if (what === 'tapword') { const l = page.getByText(a, { exact: true }).first(); if (touch) await l.tap({ timeout: 3000 }); else await l.click({ timeout: 3000 }); }
    else if (what === 'spread') { for (let i = 0; i <= 12; i++) { const h = (c + (d - c) * i / 12) / 2; await T(i ? 'touchMove' : 'touchStart', [[a - h, b], [a + h, b]]); await W(30); } await T('touchEnd', []); }
    else if (what === 'scroll') { await page.evaluate((y) => scrollBy(0, y), a); await W(400); }
    else if (what === 'key') await page.keyboard.press(a);
    else if (what === 'hover') await page.mouse.move(a, b);
    else console.log('unknown step', what);
  } catch (err) { console.log(what, a, 'did not work:', err.message.split('\n')[0]); }
  console.log('done');
} finally { clearTimeout(stop); await browser.close(); }
