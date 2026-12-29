// The public page's control paths, by mouse and by touch, judged from the page's own state (jpFront, jpDebug).
// node tools/front/check.mjs [url] [outdir] [--cpu] [--only=phone,desktop]
import { createRequire } from 'node:module';
import { mkdirSync, writeFileSync } from 'node:fs';
const { chromium } = createRequire('/Users/robin/Projects/node_modules/')('playwright');
const flags = process.argv.slice(2).filter((a) => a.startsWith('--')), [base = 'https://pixel-game-4.projects.localhost/b/sandbox-front/', out = 'target/front'] = process.argv.slice(2).filter((a) => !a.startsWith('--'));
const cpu = flags.includes('--cpu'), only = flags.find((f) => f.startsWith('--only='))?.slice(7).split(',');
mkdirSync(out, { recursive: true });
const SIZES = [['desktop', 1440, 900, false], ['tablet', 1024, 768, true], ['phone', 390, 844, true], ['small', 360, 660, true], ['landscape', 844, 390, true]].filter((s) => !only || only.includes(s[0]));
const args = cpu ? ['--disable-gpu', '--ignore-certificate-errors'] : ['--enable-unsafe-webgpu', '--enable-gpu', '--ignore-gpu-blocklist', '--use-angle=metal', '--ignore-certificate-errors'];
const url = cpu ? `${base}?gpu=0` : base;
const all = {};
let bad = 0;
const browser = await chromium.launch({ channel: 'chromium', args });
try {
  for (const [name, width, height, touch] of SIZES) {
    const ctx = await browser.newContext({ viewport: { width, height }, hasTouch: touch, isMobile: touch, deviceScaleFactor: touch ? 2 : 1, ignoreHTTPSErrors: true });
    const page = await ctx.newPage(), cdp = await ctx.newCDPSession(page);
    const log = all[name] = { checks: [], errors: [] };
    page.on('pageerror', (e) => log.errors.push(e.message));
    const ok = (what, pass, seen) => { log.checks.push({ what, pass: !!pass, seen }); if (!pass) bad++; };
    const st = () => page.evaluate(() => ({ ...jpFront.state(), n: jpDebug.view()?.particles() ?? null, paused: jpDebug.pad().paused, brush: jpDebug.pad().brush, material: jpDebug.pad().material, t: jpDebug.view()?.seconds() }));
    const wait = (ms) => page.waitForTimeout(ms);
    const shot = (k) => page.screenshot({ path: `${out}/${name}-${k}.png` });
    const touchTo = (type, points) => cdp.send('Input.dispatchTouchEvent', { type, touchPoints: points.map(([x, y], id) => ({ x, y, id })) });
    const press = (x, y) => touch ? touchTo('touchStart', [[x, y]]) : page.mouse.move(x, y).then(() => page.mouse.down());
    const drag = (x, y) => touch ? touchTo('touchMove', [[x, y]]) : page.mouse.move(x, y);
    const lift = () => touch ? touchTo('touchEnd', []) : page.mouse.up();
    const tap = async (sel) => { const l = page.locator(sel).first(); await (touch ? l.tap({ timeout: 3000 }) : l.click({ timeout: 3000 })); };
    const t0 = Date.now();
    await page.goto(url);
    await page.waitForFunction(() => globalThis.jpFront && jpDebug.pad().material && (!jpDebug.view() || jpFront.state().empty > 0), null, { timeout: 30000 });
    log.readyMs = Date.now() - t0;
    await wait(1200);
    await shot('arrive');
    if (!cpu) {
      await page.waitForFunction(() => jpFront.state().shown, null, { timeout: 8000 });
      // Ticks, the wheels' motors, and how fast its water goes, cells a second (gravity is 262 a second each second): the 95th in 100 and the mean.
      const look = () => page.evaluate(async () => { const v = jpDebug.view(), m = v.mounts(), s = []; v.sense(); await new Promise((r) => setTimeout(r, 120)); v.sense(); const c = v.copy(); for (let i = 0; i < c.length; i += 5) s.push(Math.hypot(c[i + 2], c[i + 3])); s.sort((a, b) => a - b); return { t: v.ticks(), motors: [...m].filter((_, i) => i % 14 === 6), p95: +s[Math.floor(s.length * 0.95)]?.toFixed(3), mean: +(s.reduce((a, b) => a + b, 0) / s.length).toFixed(3) }; });
      const d = await look(); await wait(3000);
      const z = await st(), e = await look(), line = await page.locator('#task').textContent(); await shot('waiting');
      ok('the opening scene runs, its wheels loose, until it is touched', z.waits && e.t > d.t && e.motors.length === 2 && e.motors.every((q) => q === 0) && !z.tried && z.undo.steps === 0, [d, e]);
      // Calm is all it asks. Left alone the water levels in about 3 s and lies still (0.004 cells a second on 29 December); it waits for the visitor.
      ok('its water lies calm', d.p95 < 25 && e.p95 < 25, [d, e]);
      ok('one line says what to do', line === 'Press and hold to pour water over the paddles.', line);
    }
    const view = await page.evaluate(() => { const r = document.querySelector('.pane canvas').getBoundingClientRect(); return [r.x, r.y, r.width, r.height]; });
    const cx = view[0] + view[2] * 0.5, cy = view[1] + view[3] * 0.35;
    log.toyShare = +(view[2] * view[3] / (width * height)).toFixed(2);
    let a = await st();
    ok('a scene is laid and water is in hand', a.hand === 'water' && (cpu ? a.scene === '@spillway' : a.scene === '@rotors' && a.n > 0), [a.scene, a.hand, a.n]);
    // First press pours, and how soon.
    await press(cx, cy);
    const first = cpu ? null : await page.evaluate(async (n) => { const t = performance.now(); while (jpDebug.view().particles() <= n && performance.now() - t < 2000) await new Promise(requestAnimationFrame); return Math.round(performance.now() - t); }, a.n);
    await wait(700); await shot('pour'); await lift(); await wait(300);
    let b = await st();
    const motors = cpu ? [] : await page.evaluate(() => [...jpDebug.view().mounts()].filter((_, i) => i % 14 === 6));
    if (!cpu) ok('the first press pours water and starts the wheels', b.n > a.n && b.material === 'water' && !b.waits && motors.length === 2 && motors.every((q) => q !== 0), [a.n, b.n, `${first} ms`, motors]);
    // Undo, then clear, then undo.
    if (!cpu) {
      ok('the press left a step to undo', b.undo.steps === 1, b.undo);
      await tap('[data-act=undo]'); await wait(500);
      let c = await st();
      ok('undo takes the poured sand away', Math.abs(c.n - a.n) < Math.max(20, 0.02 * a.n), [a.n, b.n, c.n]);
      await tap('[data-act=clear]'); const cleared = await page.evaluate(async () => { const t = performance.now(); while (jpDebug.view().particles() && performance.now() - t < 3000) await new Promise(requestAnimationFrame); return Math.round(performance.now() - t); }); c = await st();
      ok('clear empties the world', c.n === 0, [c.n, `${cleared} ms`]); await shot('clear');
      await tap('[data-act=undo]'); await wait(500); c = await st();
      ok('undo brings it back', c.n > 0.9 * a.n, c.n);
      log.undo = c.undo;
    }
    // Size by the wedge.
    const w = await page.locator('#size-wedge').boundingBox();
    const s0 = (await st()).size;
    await press(w.x + w.width * 0.55, w.y + w.height / 2); await wait(60); await drag(w.x + w.width * 0.85, w.y + w.height / 2); await wait(120);
    const cur = (await st()).cursor; await shot('sizing'); await lift();
    let s1 = (await st()).size;
    ok('dragging the wedge changes the size, shown in the world', s1 > s0 && cur, [s0, +s1.toFixed(1), cur]);
    if (touch) {
      await touchTo('touchStart', [[cx - 80, cy]]); await wait(30); await touchTo('touchStart', [[cx - 80, cy], [cx + 80, cy]]);
      for (const d of [70, 55, 40]) { await touchTo('touchMove', [[cx - d, cy], [cx + d, cy]]); await wait(40); }
      const p = await st(); await touchTo('touchEnd', []); await wait(100); const q = await st();
      ok('a pinch makes it smaller and pours nothing', q.size < s1 && p.pressed === null && !q.pinch, [+s1.toFixed(1), +q.size.toFixed(1)]);
    } else {
      await page.mouse.move(cx, cy); await page.mouse.wheel(0, 120); await wait(100); const q = await st();
      ok('the wheel makes it smaller', q.size < s1, [+s1.toFixed(1), +q.size.toFixed(1)]);
      await shot('hover');
    }
    // Materials and actions.
    await page.evaluate(() => jpFront.size(12));
    await tap('#shelf [data-pick=wood]'); let m = await st();
    ok('wood is drawn, to fall', m.kind === (cpu ? 'draw' : 'fall') && m.hand === 'wood', m.kind);
    if (!touch) { await page.mouse.move(cx, cy); await wait(80); await shot('hover-wood'); }
    await press(cx - 40, cy); await wait(80); await drag(cx + 40, cy + 10); await wait(150); await shot('draw'); await lift();
    if (!cpu) { const d = (await st()).drew; ok('letting go makes one body of it', d?.id != null, d); }
    if (!cpu) await tap('#settle [data-falls="0"]'); ok('and can be told to stay put', (await st()).kind === 'draw');
    for (const k of cpu ? ['erase'] : ['erase', 'push', 'spark']) {
      await tap(`[data-act=${k}]`); const on = await st();
      await press(cx - 30, cy); await wait(100); const at = await st(); await drag(cx + 30, cy); await wait(250);
      if (k === 'erase' || !touch) await shot(k);
      await lift();
      if (k === 'push') { const z = (await st()).size, b = await page.locator('#size-wedge').boundingBox(); await press(b.x + 12, b.y + b.height / 2); await wait(60); await lift(); await wait(60); ok('size is off with push and does not move', (await st()).size === z && await page.locator('#size-wedge').getAttribute('aria-disabled') === 'true', [z, (await st()).size]); }
      ok(`${k} is chosen and used`, on.kind === k && at.pressed === k, [on.kind, at.pressed]);
      await tap(`[data-act=${k}]`); ok(`${k} again returns to the material`, (await st()).kind === 'draw');
    }
    if (!cpu) {
      await tap('#shelf [data-pick=blob]'); const n0 = await page.evaluate(() => jpDebug.view().entities_active());
      await press(cx, cy - 20); await lift(); await wait(200);
      ok('a tap drops a blob', (await st()).kind === 'blob' && await page.evaluate(() => jpDebug.view().entities_active()), n0);
      await tap('[data-act=erase]'); await tap('[data-act=pour]'); ok('Pour keeps the blob in hand', (await st()).hand === 'blob' && await page.locator('[data-act=pour]').getAttribute('aria-pressed') === 'true', (await st()).hand);
    }
    await tap('#shelf [data-pick=water]'); ok('water pours', (await st()).kind === 'pour');
    if (!cpu) {
      await tap('[data-act=hose]'); await press(cx, cy); await wait(60); await drag(cx + 50, cy); await wait(60); const low = (await st()).hose; await drag(cx + 120, cy); await wait(60); await lift(); await wait(100);
      const h = (await st()).hose, n = (await st()).n; await wait(500);
      ok('one drag sets the hose, longer is stronger', h && Math.abs(h.aim - Math.PI / 2) < 0.1 && h.level > low.level, [low?.level, h?.level, h?.aim]);
      ok('and it sprays on after letting go', (await st()).n > n, n); await shot('hose');
      await tap('#hose-run'); ok('it stops', !(await st()).hose.on); await tap('#hose-off'); ok('and goes away', !(await st()).hose);
      await tap('[data-act=pour]'); ok('Pour takes the hand back', (await st()).kind === 'pour');
    }
    await tap('#front-pause'); ok('pause holds', (await st()).paused);
    // Counted from the picture of the world: the particle counter is only read again on Play.
    const full = () => page.evaluate(() => jpDebug.view()?.occupancy().reduce((n, k) => n + (k > 1), 0) ?? null), top = view[1] + view[3] * 0.2;
    const held = { n: await full() }; await press(cx + 60, top); await wait(400); await lift(); await wait(300); const laid = { ...await st(), n: await full() };
    ok(cpu ? 'without the GPU a pour sets it going' : 'a pour while paused is laid and stays paused', cpu ? !laid.paused : laid.paused && laid.n > held.n, [laid.paused, held.n, laid.n]);
    if (laid.paused) await tap('#front-pause'); ok('play sets it going again', !(await st()).paused);
    if (!touch) {
      await page.keyboard.press('e'); ok('E erases', (await st()).kind === 'erase'); await page.keyboard.press('e');
      await page.keyboard.press('1'); ok('1 is the first material', (await st()).hand === 'sand');
      await page.keyboard.press('Space'); ok('space pauses', (await st()).paused); await page.keyboard.press('Space');
      { const u = (await st()).undo.steps; await page.keyboard.press('Control+z'); await wait(300); ok('ctrl Z undoes', (await st()).undo.steps < u, u); }
      await page.mouse.move(cx, cy); await page.mouse.down({ button: 'right' }); await wait(80); ok('the right button erases', (await st()).pressed === 'erase'); await page.mouse.up({ button: 'right' });
    }
    // Targets, labels, what is on top of what, and the page below.
    const seen = await page.evaluate(() => {
      const on = (e) => { const r = e.getBoundingClientRect(); return r.width && r.height && r.top < innerHeight && r.left < innerWidth && r.bottom > 0 && r.right > 0; };
      const els = [...document.querySelectorAll('button,select,input,a,[role=slider]')].filter((e) => on(e) && getComputedStyle(e).pointerEvents !== 'none');
      const small = els.map((e) => { const r = e.getBoundingClientRect(); return [e.id || e.textContent.trim(), Math.round(r.width), Math.round(r.height)]; }).filter((r) => r[1] < 44 || r[2] < 44);
      const clipped = [...document.querySelectorAll('#front button span,#front button')].filter((e) => on(e) && e.scrollWidth > e.clientWidth + 1 && getComputedStyle(e).display !== 'inline').map((e) => e.textContent.trim());
      const tiny = [...document.querySelectorAll('#front *')].filter((e) => on(e) && e.children.length === 0 && e.textContent.trim() && parseFloat(getComputedStyle(e).fontSize) < 12).map((e) => e.textContent.trim());
      const words = /player|vehicle|enem|turret|weapon|workshop|motor|catapult|crate|barrel/i;
      const gameplay = [...document.querySelectorAll('body *')].filter((e) => e.children.length === 0 && !['SCRIPT', 'STYLE', 'OPTION'].includes(e.tagName) && e.checkVisibility() && words.test(e.textContent)).map((e) => e.textContent.trim().slice(0, 40));
      return { targets: els.length, small, clipped, tiny, gameplay, wide: document.documentElement.scrollWidth > innerWidth };
    });
    Object.assign(log, seen);
    ok('every target is 44 px or more', !seen.small.length, seen.small);
    ok('no label clipped or under 12 px, no sideways page', !seen.clipped.length && !seen.tiny.length && !seen.wide, [seen.clipped, seen.tiny]);
    ok('no gameplay words in sight', !seen.gameplay.length, seen.gameplay);
    if (cpu) ok('only the scenes that run without the GPU', await page.locator('a[data-scene="@pegs"]').count() === 1 && !await page.locator('a[data-scene="@mill"]').isVisible() && await page.locator('a[data-scene="@levels"]').isVisible());
    else {
      await tap('#front-scenes'); await wait(1200); await shot('scenes');
      const row = await page.evaluate(() => { const li = [...document.querySelectorAll('#more li')], y = li[0].getBoundingClientRect().top; return li.filter((e) => Math.abs(e.getBoundingClientRect().top - y) < 2).map((e) => [e.querySelector('strong').textContent, Math.round(innerHeight - e.querySelector('span').getBoundingClientRect().bottom)]); });
      ok('the first row of scenes shows its names and lines', row.every((r) => r[1] >= 0), row);
      const off = await st(); await wait(400); const off2 = await st();
      ok('out of view, the toy is held', off.away && off2.t === off.t, [off.away, off.t, off2.t]);
      await tap('[data-scene="@spillway"]'); await wait(1500); const c = await st();
      ok('the scene brings its own backdrop', await page.evaluate(() => jpBackdrop.name === 'forest' || document.querySelector('#bkd .now')?.textContent.includes('forest')), null);
      ok('a scene picture loads that scene at the top', c.scene === '@spillway' && c.hand === 'water' && c.n > 0 && !c.away && await page.evaluate(() => scrollY < 5), [c.scene, c.n]); await shot('spillway');
      const line = await page.evaluate(() => { const e = document.querySelector('#task'); return e.checkVisibility() ? e.textContent.trim() : ''; }); await wait(6000);
      ok('the scene says what to do and goes on saying it', line && await page.evaluate(() => document.querySelector('#task').checkVisibility()), line); await shot('task');
    }
    ok('no page errors', !log.errors.length, log.errors);
    await ctx.close();
  }
} finally { await browser.close(); }
writeFileSync(`${out}/check${cpu ? '-cpu' : ''}.json`, JSON.stringify(all, null, 1));
for (const [n, l] of Object.entries(all)) { console.log(`== ${n} ready ${l.readyMs} ms, toy ${l.toyShare} of the screen, undo ${JSON.stringify(l.undo)}`); for (const c of l.checks) if (!c.pass || flags.includes('--all')) console.log(c.pass ? 'ok  ' : 'FAIL', c.what, JSON.stringify(c.seen)); console.log(`${l.checks.filter((c) => c.pass).length} of ${l.checks.length}`); }
process.exit(bad ? 1 : 0);
