// Walks the released page as a newcomer would, at four sizes, and records what each action did (state from jpDebug).
// node tools/front/walk-old.mjs <url> <outdir>
import { createRequire } from 'node:module';
import { writeFileSync } from 'node:fs';
const { chromium } = createRequire('/Users/robin/Projects/node_modules/')('playwright');
const [url, out] = process.argv.slice(2);
const SIZES = [['desktop',1440,900,false],['tablet',1024,768,true],['phone',390,844,true],['landscape',844,390,true]];
const browser = await chromium.launch({ channel:'chromium', args:['--enable-unsafe-webgpu','--enable-gpu','--ignore-gpu-blocklist','--use-angle=metal','--ignore-certificate-errors'] });
const all = {};
for (const [name,width,height,touch] of SIZES) {
  const ctx = await browser.newContext({ viewport:{width,height}, hasTouch:touch, isMobile:touch, deviceScaleFactor:touch?2:1, ignoreHTTPSErrors:true });
  const page = await ctx.newPage();
  const cdp = await ctx.newCDPSession(page);
  const log = all[name] = { steps:[], errors:[] };
  page.on('pageerror', e => log.errors.push(e.message));
  const t0 = Date.now();
  await page.goto(url);
  const state = () => page.evaluate(() => { const p = globalThis.jpDebug?.pad(); const v = globalThis.jpDebug?.view?.(); return { mode:p?.mode, material:p?.material, brush:p?.brush, n:v?.particles?.(), dialog:[...document.querySelectorAll('[role=dialog]')].filter(d=>d.getBoundingClientRect().width).map(d=>d.textContent.slice(0,90)), status:document.getElementById('status')?.textContent.slice(0,140) }; });
  let k = 0;
  const step = async (what, act) => { try { await act(); } catch (e) { log.steps.push({what, failed:e.message.split('\n')[0]}); return; } await page.waitForTimeout(500); await page.screenshot({ path:`${out}/${name}-${k}.png` }); log.steps.push({ k:k++, what, ms:Date.now()-t0, ...await state() }); };
  const hold = async (x,y,ms,dx=0) => { if (touch) { await cdp.send('Input.dispatchTouchEvent',{type:'touchStart',touchPoints:[{x,y}]}); for(let i=1;i<=10;i++){ await page.waitForTimeout(ms/10); await cdp.send('Input.dispatchTouchEvent',{type:'touchMove',touchPoints:[{x:x+dx*i/10,y}]}); } await cdp.send('Input.dispatchTouchEvent',{type:'touchEnd',touchPoints:[]}); } else { await page.mouse.move(x,y); await page.mouse.down(); await page.mouse.move(x+dx,y,{steps:10}); await page.waitForTimeout(ms); await page.mouse.up(); } };
  const tap = async sel => { const l = page.locator(sel).filter({visible:true}).first(); touch ? await l.tap({timeout:2500}) : await l.click({timeout:2500}); };
  const cx = width/2, cy = height*.4;
  await step('arrive, 3 s', () => page.waitForTimeout(3000));
  await step('press the middle of the picture', () => hold(cx,cy,800));
  await step('dismiss what is in the way', () => page.keyboard.press('Escape'));
  await step('press and hold in the picture', () => hold(cx,cy,1800,width*.12));
  if (touch) await step('pinch to make it bigger', async () => { for (const [ty,d] of [['touchStart',30],['touchMove',50],['touchMove',80],['touchMove',110]]) { await cdp.send('Input.dispatchTouchEvent',{type:ty,touchPoints:[{x:cx-d,y:cy,id:0},{x:cx+d,y:cy,id:1}]}); await page.waitForTimeout(80);} await cdp.send('Input.dispatchTouchEvent',{type:'touchEnd',touchPoints:[]}); });
  else await step('mouse wheel up twice', async () => { await page.mouse.wheel(0,-120); await page.mouse.wheel(0,-120); });
  await step('find a size control', () => tap(touch ? '#mob-tune-btn' : '#size'));
  await step('close it', () => touch ? tap('#mob-tune-btn') : page.waitForTimeout(100));
  await step('open the materials', () => touch ? tap('#mob-mat') : tap('#palette button:nth-child(4)'));
  await step('close with escape', () => page.keyboard.press('Escape'));
  await step('undo with ctrl z', () => page.keyboard.press('Control+z'));
  // Frame times over a fixed five second pour, water, default size.
  log.frames = await (async () => {
    await page.evaluate(() => { const f = globalThis.__f = []; let l = performance.now(); const go = t => { f.push(t-l); l = t; if (f.length < 2000) requestAnimationFrame(go); }; requestAnimationFrame(go); });
    await hold(cx,cy,5000,width*.1);
    return page.evaluate(() => { const f = globalThis.__f.slice(2).sort((a,b)=>a-b); const q = p => +f[Math.floor(f.length*p)].toFixed(1); return { n:f.length, p50:q(.5), p95:q(.95), p99:q(.99), status:document.getElementById('status').textContent, particles:jpDebug.view()?.particles?.() }; });
  })();
  log.targets = await page.evaluate(() => [...document.querySelectorAll('button,select,input,[role=slider],a')].map(e => { const r = e.getBoundingClientRect(); return { id:e.id||e.className, t:(e.getAttribute('aria-label')||e.textContent).trim().slice(0,24), w:Math.round(r.width), h:Math.round(r.height), x:Math.round(r.x), y:Math.round(r.y) }; }).filter(r => r.w && r.h && r.x < innerWidth && r.y < innerHeight && r.x+r.w > 0));
  await ctx.close();
}
await browser.close();
writeFileSync(`${out}/walk.json`, JSON.stringify(all,null,1));
for (const [n,l] of Object.entries(all)) { console.log('==',n,l.errors.join('|')); for (const s of l.steps) console.log(JSON.stringify(s)); console.log(JSON.stringify(l.frames)); console.log('targets',l.targets.length,'under 44:',l.targets.filter(t=>t.w<44||t.h<44).length); }
