// Undo, blobs and quick taps, from recorded state: after every action the steps held, particles, blobs alive, and
// how many worlds the engine set aside. One line an action. Stops itself after 110 s.
// node tools/front/undo-trial.mjs [url] [--only=desktop,phone,side]
import { createRequire } from 'node:module';
const { chromium } = createRequire('/Users/robin/Projects/node_modules/')('playwright');
const flags = process.argv.slice(2).filter((a) => a.startsWith('--')), [url = 'https://pixel-game-4.projects.localhost/b/sandbox-front/'] = process.argv.slice(2).filter((a) => !a.startsWith('--'));
const only = flags.find((f) => f.startsWith('--only='))?.slice(7).split(',');
const SIZES = [['desktop', 1440, 900, false], ['phone', 390, 844, true], ['side', 844, 390, true]].filter((s) => !only || only.includes(s[0]));
// [what, gap in ms before the next]; quick is what a visitor's fast hand does.
const RUNS = {
  'slow, no blob': [['sand', 1200], ['water', 1200], ['undo', 900], ['undo', 900]],
  'quick, no blob': [['sand', 120], ['water', 120], ['sand', 900], ['undo', 700], ['undo', 700], ['undo', 700]],
  'blob alone': [['blob', 1200], ['undo', 900]],
  'sand, blob, water': [['sand', 700], ['blob', 700], ['water', 900], ['undo', 700], ['undo', 700], ['undo', 700]],
  'quick with blobs': [['sand', 100], ['blob', 100], ['water', 100], ['blob', 900], ['undo', 700], ['undo', 700], ['undo', 700], ['undo', 700]],
  'spark by a blob': [['blob', 700], ['gunpowder', 900], ['spark', 1500], ['undo', 900], ['undo', 900], ['undo', 900]],
};
const browser = await chromium.launch({ channel: 'chromium', args: ['--enable-unsafe-webgpu', '--enable-gpu', '--ignore-gpu-blocklist', '--use-angle=metal', '--ignore-certificate-errors'] });
const stop = setTimeout(() => { console.log('110 s, stopping'); browser.close(); }, 110000);
try {
  for (const [name, width, height, touch] of SIZES) {
    const ctx = await browser.newContext({ viewport: { width, height }, hasTouch: touch, isMobile: touch, deviceScaleFactor: touch ? 2 : 1, ignoreHTTPSErrors: true, reducedMotion: 'reduce' });
    const page = await ctx.newPage(), cdp = await ctx.newCDPSession(page);
    page.on('pageerror', (e) => console.log('ERROR', e.message));
    await page.goto(url);
    await page.waitForFunction(() => globalThis.jpFront?.state().empty > 0, null, { timeout: 30000 });
    await page.waitForTimeout(1000);
    await page.evaluate(() => {
      const v = jpDebug.view(), P = Object.getPrototypeOf(v), T = globalThis.trial = { took: 0 };
      const wrap = (k, f) => { const was = P[k]; P[k] = function (...a) { const r = was.apply(this, a); f(r); return r; }; };
      wrap('hold_setup', () => { T.took++; });
    });
    const read = () => page.evaluate(() => { const v = jpDebug.view(), n = v.entity_count(); return { steps: jpFront.state().undo.steps, n: v.particles(), blobs: n, took: trial.took }; });
    const tap = (sel) => { const l = page.locator(sel).first(); return touch ? l.tap({ timeout: 3000 }) : l.click({ timeout: 3000 }); };
    const r = await page.evaluate(() => { const b = document.querySelector('.pane canvas').getBoundingClientRect(); return [b.x, b.y, b.width, b.height]; });
    const press = async (x, y, ms) => {
      if (touch) await cdp.send('Input.dispatchTouchEvent', { type: 'touchStart', touchPoints: [{ x, y }] }); else { await page.mouse.move(x, y); await page.mouse.down(); }
      await page.waitForTimeout(ms);
      if (touch) await cdp.send('Input.dispatchTouchEvent', { type: 'touchEnd', touchPoints: [] }); else await page.mouse.up();
    };
    for (const [run, list] of Object.entries(RUNS)) {
      await tap('[data-act=clear]'); await page.waitForTimeout(900);
      const s = await read(); console.log(`\n${name}: ${run}\n  start      steps ${s.steps} particles ${s.n} blobs ${s.blobs}`);
      let i = 0, before = s;
      for (const [what, gap] of list) {
        if (what === 'undo') await tap('[data-act=undo]').catch(() => console.log('  (Undo is grey)'));
        else {
          if (what === 'spark') await tap('[data-act=spark]'); else await tap(`[data-pick="${what}"]`);
          const at = what === 'spark' ? i - 1 : i++;
          await press(r[0] + r[2] * (0.25 + 0.15 * at), r[1] + r[3] * (what === 'spark' ? 0.93 : 0.45), what === 'gunpowder' ? 500 : 60);
        }
        await page.waitForTimeout(gap);
        const q = await read();
        console.log(`  ${what.padEnd(10)} steps ${q.steps} particles ${q.n} blobs ${q.blobs}  set aside ${q.took - before.took}`);
        before = q;
      }
    }
    // A 60 ms tap of sand: how much there is and for how long.
    await tap('[data-act=clear]'); await page.waitForTimeout(600); await tap('[data-pick="sand"]');
    await press(r[0] + r[2] * 0.5, r[1] + r[3] * 0.4, 60);
    const amounts = [];
    for (let k = 0; k < 10; k++) { await page.waitForTimeout(150); amounts.push((await read()).n); }
    console.log(`\n${name}: a 60 ms tap of sand, particles each 150 ms: ${amounts.join(' ')}`);
    // Paused: sand, water over it, a blob, then Undo twice, then Play.
    await tap('[data-act=clear]'); await page.waitForTimeout(600);
    await tap('#front-pause'); await page.waitForTimeout(300);
    const world = () => page.evaluate(() => { const v = jpDebug.view(), c = { grains: 0, liquid: 0 }; for (const k of v.occupancy()) { if (k === 2) c.grains++; else if (k === 3) c.liquid++; } return { ...c, blobs: v.entity_count(), ticks: v.ticks(), play: document.getElementById('front-pause').textContent, steps: jpFront.state().undo.steps }; });
    const say = async (what) => { await page.waitForTimeout(400); console.log(`  ${what.padEnd(14)} ${JSON.stringify(await world())}`); };
    console.log(`\n${name}: while paused`);
    await say('paused');
    await tap('[data-pick="sand"]'); await press(r[0] + r[2] * 0.4, r[1] + r[3] * 0.5, 300); await say('sand');
    await tap('[data-pick="water"]'); await press(r[0] + r[2] * 0.6, r[1] + r[3] * 0.5, 60); await say('water');
    await tap('[data-pick="blob"]'); await press(r[0] + r[2] * 0.75, r[1] + r[3] * 0.5, 60); await say('blob');
    await page.screenshot({ path: `/tmp/jelly-paused-${name}.png` });
    await tap('[data-act=undo]'); await say('undo'); await tap('[data-act=undo]'); await say('undo');
    await tap('#front-pause'); await page.waitForTimeout(800); await say('play');
    await ctx.close();
  }
} finally { clearTimeout(stop); await browser.close(); }
