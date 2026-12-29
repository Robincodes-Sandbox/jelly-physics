// The hose and drawn bodies on the real controls, from recorded state (pixel-game-4#513).
// node tools/front/hose-draw-trial.mjs <folder> <desktop|phone|side> <pour,stills,spark,hose,push,cross-still,cross-follow,angles,draw,undo,jets> [url]
// stills: the hose at two angles and two pressures, then a drawn body falling, hit and floating, each with its series.
// spark: what the page says for each material. hose: reach at three drags. push: a blob in the jet at three drags.
// draw: a sketched body's place and angle as it falls, takes the hose, and has water put under it. undo: both undone,
// cleared and brought back. Series go to <folder>/<kind>-<part>.json, a picture for each. GPU, stops itself at 115 s.
import { createRequire } from 'node:module';
import { mkdirSync, writeFileSync } from 'node:fs';
const { chromium } = createRequire('/Users/robin/Projects/node_modules/')('playwright');
const [out, kind, parts, url = 'https://pixel-game-4.projects.localhost/b/sandbox-front/'] = process.argv.slice(2);
mkdirSync(out, { recursive: true });
const [width, height, touch] = { desktop: [1440, 900, false], phone: [390, 844, true], side: [844, 390, true] }[kind];
const browser = await chromium.launch({ channel: 'chromium', args: ['--enable-unsafe-webgpu', '--enable-gpu', '--ignore-gpu-blocklist', '--use-angle=metal', '--ignore-certificate-errors'] });
const stop = setTimeout(() => { console.log('115 s, stopping'); browser.close(); }, 115000);
try {
  const ctx = await browser.newContext({ viewport: { width, height }, hasTouch: touch, isMobile: touch, deviceScaleFactor: touch ? 2 : 1, ignoreHTTPSErrors: true, reducedMotion: 'reduce' });
  const page = await ctx.newPage(), cdp = await ctx.newCDPSession(page), wait = (ms) => page.waitForTimeout(ms);
  page.on('pageerror', (e) => console.log('ERROR', e.message));
  page.on('console', (m) => { if (m.type() === 'error') console.log('console', m.text().slice(0, 300)); });
  await page.goto(url);
  await page.waitForFunction(() => globalThis.jpFront?.state().empty > 0, null, { timeout: 30000 });
  await wait(700);
  const tap = async (sel) => { const l = page.locator(sel).first(); if (touch) await l.tap({ timeout: 3000 }); else await l.click({ timeout: 3000 }); await wait(60); };
  const pick = (m) => tap(`#shelf [data-pick="${m}"]`), act = async (a) => { const b = `#front [data-act="${a}"]`; if (await page.locator(b).getAttribute('aria-pressed') !== 'true') await tap(b); };
  const state = () => page.evaluate(() => jpFront.state());
  const says = () => page.evaluate(() => { const s = document.getElementById('settle'); return s.hidden ? null : [...s.children].filter((e) => e.offsetWidth).map((e) => e.textContent).join(' | '); });
  const shot = (n) => page.screenshot({ path: `${out}/${kind}-${n}.png` });
  const box = await page.evaluate(() => { const b = document.querySelector('.pane canvas').getBoundingClientRect(); return [b.x, b.y, b.width, b.height]; });
  const at = ([x, y]) => ({ x: box[0] + box[2] * x, y: box[1] + box[3] * y });
  // points: fractions of the toy, or {dx, dy} css px from the first.
  const stroke = async (points, ms = 16, hold = 0) => {
    const from = at(points[0]), to = points.map((p) => (Array.isArray(p) ? at(p) : { x: from.x + p.dx, y: from.y + p.dy }));
    if (touch) await cdp.send('Input.dispatchTouchEvent', { type: 'touchStart', touchPoints: [to[0]] }); else { await page.mouse.move(to[0].x, to[0].y); await page.mouse.down(); }
    for (let i = 1; i < to.length; i++) for (let k = 1; k <= 4; k++) {
      const p = { x: to[i - 1].x + (to[i].x - to[i - 1].x) * k / 4, y: to[i - 1].y + (to[i].y - to[i - 1].y) * k / 4 };
      if (touch) await cdp.send('Input.dispatchTouchEvent', { type: 'touchMove', touchPoints: [p] }); else await page.mouse.move(p.x, p.y);
      await wait(ms);
    }
    if (hold) await wait(hold);
    if (touch) await cdp.send('Input.dispatchTouchEvent', { type: 'touchEnd', touchPoints: [] }); else await page.mouse.up();
  };
  const press = (p, ms = 60) => stroke([p], 0, ms);
  const ring = (cx, cy, r, n = 14, end = 0.93) => Array.from({ length: n }, (_, i) => { const a = i / (n - 1) * end * 2 * Math.PI; return [cx + r * Math.cos(a), cy + r * Math.sin(a) * box[2] / box[3]]; });
  const save = (n, v) => writeFileSync(`${out}/${kind}-${n}.json`, JSON.stringify(v));
  await page.evaluate(() => {
    const c = document.querySelector('.pane canvas');
    globalThis.trialRead = () => {
      const v = jpDebug.view(), [W, H] = jpFront.state().world; v.sense();
      const liquid = [], names = globalThis.trialNames ??= Object.fromEntries(JSON.parse(v.materials()).map((m) => [m.name, m.id]));
      // The furthest water in the air: two cells of it together, above the lowest fifth.
      let far = 0, low = 0;
      for (let y = Math.round(H * 0.2); y < H; y += 3) for (let x = W - 4; x > far; x -= 3) if (v.material_at(x, y) === names.water && v.material_at(x - 2, y) === names.water) { far = x; break; }
      for (let y = 2; y < H * 0.2; y += 3) for (let x = 2; x < W; x += 3) if (v.material_at(x, y) === names.water) low++;
      const blobs = [];
      for (let id = 0, left = v.entity_count(); left && id < 5000; id++) { const e = v.entity_pose_v1(id); if (e.length) { left--; blobs.push([+(e[0] / W).toFixed(4), +(e[1] / H).toFixed(4), +e[2].toFixed(2), +e[3].toFixed(2)]); } }
      const d = jpFront.state().drew, ids = [...v.body_trace().matchAll(/^body (\d+)/gm)].map((m) => +m[1]), id = ids.includes(d?.id) ? d.id : ids.at(-1), b = id != null ? [...v.body_pose(id)] : null; // Undo gives a body a new id
      return { t: Math.round(performance.now()), far: +(far / W).toFixed(3), low, n: v.particles(), full: +v.fullness().toFixed(3), blobs, bodies: ids.length, body: b && [+(b[0] / W).toFixed(4), +(b[1] / H).toFixed(4), +(b[2] * 180 / Math.PI).toFixed(1)] };
    };
  });
  const record = async (ms, every = 100) => { const s = [], end = Date.now() + ms; while (Date.now() < end) { s.push(await page.evaluate(() => trialRead())); await wait(every); } return s; };
  const brief = (h) => h && { aim: Math.round(h.aim * 180 / Math.PI), level: +h.level.toFixed(2), bars: h.bars, on: h.on, px: h.px, of: h.material };
  const full = 170;
  const LEVELS = { low: 30, middle: 0.55 * full, high: full + 20 };

  for (const part of parts.split(',')) {
    await act('clear'); await wait(400);
    if (part === 'spark') {
      for (const m of ['wood', 'sand', 'water', 'ice', 'oil', 'gunpowder', 'air']) {
        await act('clear'); await wait(250);
        if (m !== 'air') { await pick(m); if (m === 'wood') await tap('[data-falls="0"]'); await stroke([[0.35, 0.8], [0.65, 0.8]], 60, 500); await wait(900); }
        await act('spark'); const first = await says();
        await press([0.5, m === 'water' || m === 'oil' ? 0.985 : m === 'wood' ? 0.8 : 0.975], 120); await wait(120);
        console.log('spark on', m, '| chosen:', first, '| after:', await says());
        if (m === 'wood') { await shot('spark-wood'); await tap('[data-falls="1"]').catch(() => {}); }
        if (m === 'gunpowder') await shot('spark-gunpowder');
      }
    }
    if (part === 'hose' || part === 'push') {
      const all = {};
      for (const [level, drag] of Object.entries(LEVELS)) {
        await act('clear'); await wait(400);
        if (part === 'push') { await pick('blob'); await press([0.42, 0.9]); await wait(1200); }
        await pick('water');
        await act('hose');
        const from = part === 'push' ? [0.12, 0.86] : [0.08, 0.35];
        await stroke([from, { dx: drag, dy: 0 }], 12);
        const h = brief((await state()).hose), s = await record(part === 'push' ? 2600 : 1500, 60);
        await shot(`${part}-${level}`);
        all[level] = { hose: h, s };
        const x0 = s[0].blobs[0]?.[0];
        console.log(part, level, JSON.stringify(h), part === 'hose' ? `reach ${Math.max(...s.map((r) => r.far))} of the width` : `blob from ${x0} furthest ${Math.max(...s.map((r) => r.blobs[0]?.[0] ?? 0))} fastest ${Math.max(...s.map((r) => r.blobs[0]?.[2] ?? 0))} m/s`, 'particles', s.at(-1).n, 'full', s.at(-1).full);
      }
      save(part, all);
    }
    if (part === 'pour') {
      for (const [m, x] of [['sand', 0.3], ['water', 0.7]]) { await pick(m); await act('pour'); const n = (await page.evaluate(() => trialRead())).n; await press([x, 0.4], 1500); await wait(900); console.log('pour', m, 'particles', n, 'to', (await page.evaluate(() => trialRead())).n); }
      await shot('pour'); console.log('build', await page.evaluate(() => document.getElementById('status').textContent));
    }
    if (part === 'cross-still' || part === 'cross-follow') {
      // A wooden block on the floor and the hose level with its middle: how far it goes in 5 s at three strengths, the
      // hose left where it is, or put down again close behind the block every 0.4 s.
      const all = {}, follow = part === 'cross-follow';
      for (const [size, w] of [['small', 0.1], ['large', 0.24]]) for (const [level, drag] of Object.entries(LEVELS)) {
        await act('clear'); await wait(300); await pick('wood'); await act('draw'); await page.evaluate(() => jpFront.size(6));
        const h = w * box[2] / box[3], x = 0.24 + w / 2, y = 0.9 - h / 2, k = 0.42;
        await stroke([[x - k * w, y - k * h], [x + k * w, y - k * h], [x + k * w, y + k * h], [x - k * w, y + k * h], [x - k * w, y - k * h + 0.004]], 10); await wait(1200);
        const drew = (await state()).drew, rest = await page.evaluate(() => trialRead());
        if (!rest.body) { console.log(part, size, level, 'no block'); continue; }
        await pick('water'); await act('hose'); await page.evaluate(() => jpFront.size(14));
        const lie = 1 - rest.body[1], half = drew.w / 2 / (await state()).world[0], put = (bx, by) => stroke([[Math.max(0.05, bx - half - 0.1), by], { dx: drag, dy: 0 }], 4);
        await put(rest.body[0], lie); const hose = brief((await state()).hose), s = [], end = Date.now() + 5000; let next = Date.now() + 400;
        while (Date.now() < end) {
          const r = await page.evaluate(() => trialRead()); s.push(r);
          if (follow && r.body && Date.now() > next && r.body[0] < 0.8) { await put(r.body[0], Math.min(0.97, 1 - r.body[1])); next = Date.now() + 400; }
          await wait(60);
        }
        await shot(`${part}-${size}-${level}`); all[`${size} ${level}`] = { hose, drew, rest, s };
        const b = s.filter((r) => r.body), x0 = rest.body[0], far = Math.max(...b.map((r) => r.body[0])), hit = b.find((r) => r.body[0] + half > 0.94);
        console.log(part, size, `${drew.w}x${drew.h}`, level, JSON.stringify(hose), `from ${x0} furthest ${far} end ${b.at(-1).body[0]}`, hit ? `at the far wall after ${hit.t - s[0].t} ms` : 'not across', 'every second', [0, 1, 2, 3, 4].map((t) => b.find((r) => r.t - s[0].t >= t * 1000)?.body.slice(0, 2).join('/')).join(' '), 'full', s.at(-1).full);
      }
      save(part, all);
    }
    if (part === 'stills') {
      const all = {}, last = (s) => JSON.stringify(s.at(-1).body);
      for (const [level, drag] of [['low', 45], ['high', full + 20]]) for (const [n, deg] of [['level', 0], ['up', 50]]) {
        await act('clear'); await wait(300); await pick('water'); await act('hose');
        const a = deg * Math.PI / 180;
        await stroke([[0.12, 0.6], { dx: drag * Math.cos(a), dy: -drag * Math.sin(a) }], 12);
        const h = brief((await state()).hose), s = await record(1500, 60); await shot(`still-hose-${n}-${level}`);
        all[`hose ${n} ${level}`] = { hose: h, s }; console.log('still hose', n, level, JSON.stringify(h), 'reach', Math.max(...s.map((r) => r.far)));
        await tap('#hose-off');
      }
      await act('clear'); await wait(300); await act('draw');
      await stroke(ring(0.5, 0.25, 0.08), 12); let s = await record(120, 20); await shot('still-shape-falling'); console.log('still falling', JSON.stringify(s[0].body), 'to', last(s));
      s = s.concat(await record(1200)); all.falls = s; console.log('landed', last(s));
      await pick('water'); await act('hose'); await stroke([[0.2, 0.86], { dx: full, dy: 0 }], 12);
      s = await record(600, 50); await shot('still-shape-hit'); s = s.concat(await record(1200)); all.hit = s; console.log('still hit', JSON.stringify(s[0].body), 'to', last(s));
      await stroke([[0.2, 0.4], { dx: full, dy: -20 }], 12); s = await record(12000, 300); await tap('#hose-run'); await wait(8000);
      s.push(await page.evaluate(() => trialRead())); await shot('still-shape-floating'); all.floats = s; console.log('still floating', JSON.stringify(s[0].body), 'to', last(s), 'full', s.at(-1).full);
      save('stills', all);
    }
    if (part === 'angles') {
      await pick('water'); await act('hose');
      for (const [n, dx, dy] of [['down', 0, 100], ['right', 100, 0], ['up right', 75, -75], ['up', 0, -100], ['left', -100, 0]]) {
        await stroke([[0.5, 0.5], { dx, dy }], 12); await wait(350); console.log('aim', n, JSON.stringify(brief((await state()).hose))); await shot(`aim-${n.replace(' ', '-')}`);
      }
    }
    if (part === 'draw') {
      const all = {}, tell = (n, s) => { all[n] = s; const b = s.map((r) => r.body).filter(Boolean); console.log('draw', n, b.length ? `x ${b[0][0]} to ${b.at(-1)[0]}, height ${b[0][1]} to ${b.at(-1)[1]}, angle ${b[0][2]} to ${b.at(-1)[2]}, most ${Math.max(...b.map((q) => Math.abs(q[2])))}` : 'no body'); };
      await act('draw'); console.log('says', await says());
      await page.evaluate(() => jpFront.size(8));
      await stroke(ring(0.5, 0.35, 0.09), 16); console.log('drew', JSON.stringify((await state()).drew), await says());
      tell('falls', await record(1500)); await shot('draw-fell');
      await pick('water'); await act('hose'); await stroke([[0.2, 0.86], { dx: full, dy: 0 }], 12);
      tell('hit by the hose', await record(2200)); await shot('draw-hit');
      await stroke([[0.2, 0.4], { dx: full, dy: -20 }], 12); tell('water rising', await record(9000, 300)); await shot('draw-floats');
      save('draw', all);
      await act('clear'); await act('draw');
      for (const [n, pts] of [['line', [[0.3, 0.3], [0.45, 0.32], [0.6, 0.3]]], ['open box', [[0.3, 0.3], [0.3, 0.5], [0.5, 0.5], [0.5, 0.3], [0.32, 0.29]]], ['crossing', [[0.3, 0.3], [0.5, 0.55], [0.5, 0.3], [0.3, 0.55]]], ['speck', [[0.7, 0.4]]], ['scribble', [[0.6, 0.3], [0.62, 0.31], [0.6, 0.32], [0.63, 0.3], [0.61, 0.33]]]]) {
        await stroke(pts, 12, 40); const d = (await state()).drew; await wait(80); await shot(`shape-${n.replace(' ', '-')}`); await wait(1200); const r = await page.evaluate(() => trialRead());
        console.log('shape', n, JSON.stringify(d), 'rests', JSON.stringify(r.body));
      }
      await shot('shapes-rest');
    }
    if (part === 'jets') {
      // Every particle of the running jet, and the numbers the dots are worked out from, at five strengths and two aims.
      const all = [], runs = [];
      for (const k of [0.1, 0.22, 0.4, 0.7, 1]) for (const deg of [0, 25, 50, 72]) runs.push(['water', 14, k, deg]);
      for (const size of [6, 24]) for (const k of [0.15, 0.4]) runs.push(['water', size, k, 50]);
      for (const m of ['sand', 'lava', 'oil', 'honey']) for (const k of [0.15, 0.5]) runs.push([m, 14, k, 50]);
      for (const [m, size, k, deg] of runs) {
        await act('clear'); await wait(200); await pick(m); await page.evaluate((n) => jpFront.size(n), size); await act('hose');
        const a = deg * Math.PI / 180, d = 14 + k * (full - 14);
        await stroke([[0.12, 0.6], { dx: d * Math.cos(a), dy: -d * Math.sin(a) }], 8); await wait(1200);
        const r = await page.evaluate(async () => { const v = jpDebug.view(), out = []; for (let i = 0; i < 4; i++) { v.sense(); await new Promise((r) => setTimeout(r, 80)); v.sense(); out.push([...v.copy()]); } return { hose: jpFront.state().hose, world: jpFront.state().world, path: jpFront.path(), out }; });
        all.push({ deg, ...r });
        if (k < 0.3) await shot(`jet-${m}-${size}-${k}-${deg}`);
      }
      save('jets', all); console.log('jets', all.length, 'particles', all.map((r) => r.out[0].length / 5).join(' '));
    }
    if (part === 'wet') {
      // Water in a drawn shape: particles whose centre lies inside it, more than two pixels from its edge, as it is
      // hosed, floats and settles. Then the water's height across the box after the hose stops.
      const look = () => page.evaluate(() => { const v = jpDebug.view(); v.sense(); const d = jpFront.state().drew, c = v.copy(), b = wetLog.get(v.copy_tick()) ?? [NaN, NaN, NaN], [W, H] = jpFront.state().world, R = Math.min(d.w, d.h) / 2 - 2, top = Array(12).fill(0); let within = 0, deep = 0;
        for (let i = 0; i < c.length; i += 5) { const r = Math.hypot(c[i] - b[0], c[i + 1] - b[1]); if (r < R) within++; if (r < R - 6) deep++; }
        const o = v.occupancy(); for (let k = 0; k < 12; k++) { const x = Math.round((k + 0.5) / 12 * W); let n = 0; for (let y = 0; y < H; y++) if (o[y * W + x] === 3) n++; top[k] = n; }
        return { t: Math.round(performance.now()), within, deep, n: c.length / 5, body: b.map((q) => +q.toFixed(2)), top }; });
      await pick('wood'); await act('draw'); await stroke(ring(0.5, 0.25, 0.08), 12); await wait(1300);
      // The shape's place at every tick: a particle copy is some ticks old when it lands, and is held against its own.
      await page.evaluate(() => { globalThis.wetLog = new Map(); const log = () => { const v = jpDebug.view(), d = jpFront.state().drew; if (d?.id != null) wetLog.set(v.ticks(), [...v.body_pose(d.id)]); requestAnimationFrame(log); }; log(); });
      await pick('water'); await act('hose'); await stroke([[0.2, 0.86], { dx: full, dy: 0 }], 12);
      const s = []; for (let i = 0; i < 6; i++) { await wait(300); s.push(await look()); } await shot('wet-hit');
      await stroke([[0.2, 0.4], { dx: full, dy: -20 }], 12); for (let i = 0; i < 24; i++) { await wait(400); s.push(await look()); }
      await tap('#hose-run'); const stopped = s.length; for (let i = 0; i < 20; i++) { await wait(500); s.push(await look()); if (i === 3 || i === 9) await shot(`wet-${(i + 1) / 2}s`); }
      await shot('wet-10s'); save('wet', { stopped, s });
      console.log('wet: most inside', Math.max(...s.map((r) => r.within)), 'deep', Math.max(...s.map((r) => r.deep)), 'of', s.at(-1).n);
      for (const i of [stopped - 1, stopped + 1, stopped + 3, stopped + 5, stopped + 9, stopped + 13, stopped + 19]) console.log('after', ((s[i].t - s[stopped - 1].t) / 1000).toFixed(1), 's heights', s[i].top.join(' '), 'inside', s[i].within);
    }
    if (part === 'pin') {
      // A shape that stays put, hosed for two seconds: how much of it is still where it was drawn.
      const held = () => page.evaluate(() => { const v = jpDebug.view(), [W, H] = jpFront.state().world, wood = trialNames.wood; v.sense(); let n = 0; for (let y = Math.round(H * 0.4); y < H * 0.9; y++) for (let x = Math.round(W * 0.3); x < W * 0.7; x++) if (v.material_at(x, y) === wood) n++; return n; });
      await pick('wood'); await act('draw'); await tap('[data-falls="0"]'); await stroke(ring(0.5, 0.35, 0.08), 12); await wait(200);
      const r = await page.evaluate(() => trialRead()), first = await held();
      await pick('water'); await act('hose'); await stroke([[0.12, 0.35], { dx: full, dy: 0 }], 12); await wait(2000);
      console.log('pin: wood cells', first, 'after two seconds of the hose', await held(), 'bodies', r.bodies); await shot('pin');
      await act('undo'); await wait(300); await act('undo'); await wait(300); console.log('pin: undone, wood cells', await held());
    }
    if (part === 'undo') {
      const say = async (n) => { const s = await state(), r = await page.evaluate(() => trialRead()); console.log('undo:', n, '| steps', s.undo.steps, '| hose', JSON.stringify(brief(s.hose)), '| water', r.n, '| bodies', r.bodies, JSON.stringify(r.body), '|', await says()); };
      await act('draw'); await stroke(ring(0.7, 0.3, 0.07), 14); await wait(900); await say('drawn');
      await pick('water'); await act('hose'); await stroke([[0.15, 0.4], { dx: 80, dy: 0 }], 12); await wait(500); await say('hose out');
      await stroke([[0.15, 0.4], { dx: 0, dy: -80 }], 12); await wait(400); await say('aimed up');
      await act('pour'); await wait(300); await say('Pour in hand'); await act('hose');
      await act('undo'); await wait(500); await say('undo, first aim back');
      await act('undo'); await wait(500); await say('undo, no hose');
      await act('undo'); await wait(500); await say('undo, no body');
      await act('draw'); await stroke(ring(0.7, 0.3, 0.07), 14); await wait(400);
      await act('hose'); await stroke([[0.15, 0.4], { dx: 80, dy: 0 }], 12); await wait(500); await say('both again');
      await act('clear'); await wait(400); await say('cleared'); await shot('undo-cleared');
      await act('undo'); await wait(500); await say('clear undone');
      await tap('#hose-run'); await wait(200); await say('stopped'); await tap('#hose-off'); await wait(200); await say('removed'); await act('undo'); await wait(300); await say('remove undone');
    }
  }
} finally { clearTimeout(stop); await browser.close().catch(() => {}); }
