// Drives the viewer with a stand-in controller (navigator.getGamepads stubbed, the standard layout an Xbox pad reports)
// and checks each control from the viewer's own state (jpDebug.pad()), not from pictures. Non-zero on any miss.
// node tools/pad-check.mjs [url]     (add ?gpu=0 to the url for the CPU path)
import { createRequire } from 'node:module';
const require = createRequire('/Users/robin/Projects/node_modules/');
const { chromium } = require('playwright');

const url = process.argv[2] ?? 'https://pixel-game-4.projects.localhost/b/pad-menu/';
const browser = await chromium.launch({
  channel: 'chromium',
  args: ['--ignore-certificate-errors', '--enable-unsafe-webgpu', '--enable-gpu', '--ignore-gpu-blocklist', '--use-angle=metal'],
});
const page = await browser.newPage({ viewport: { width: 1400, height: 900 }, ignoreHTTPSErrors: true });
await page.addInitScript(() => {
  const pad = { id: 'Xbox Wireless Controller (STANDARD GAMEPAD)', index: 0, connected: false, mapping: 'standard', timestamp: 0,
    axes: [0, 0, 0, 0], buttons: Array.from({ length: 17 }, () => ({ pressed: false, touched: false, value: 0 })) };
  globalThis.stubPad = pad;
  navigator.getGamepads = () => [pad.connected ? pad : null, null, null, null];
});
const errors = [];
page.on('console', (m) => { if (m.type() === 'error') errors.push(m.text()); });
page.on('pageerror', (e) => errors.push(`pageerror ${e.message}`));

const B = { A: 0, B: 1, X: 2, Y: 3, LB: 4, RB: 5, LT: 6, RT: 7, BACK: 8, START: 9, UP: 12, DOWN: 13, LEFT: 14, RIGHT: 15 };
const wait = (ms) => page.waitForTimeout(ms);
const axes = (a) => page.evaluate((a) => { stubPad.axes = a; }, a);
const button = (i, v) => page.evaluate(([i, v]) => { stubPad.buttons[i] = { pressed: v > 0.5, touched: v > 0, value: v }; }, [i, v]);
const tap = async (i) => { await button(i, 1); await wait(80); await button(i, 0); await wait(80); };
const st = () => page.evaluate(() => jpDebug.pad());
const dom = (js) => page.evaluate(js);
// A UI state reached a frame or two after the tap, not on it: true once it holds, false after 2 s.
const soon = (js) => page.waitForFunction(js, null, { timeout: 2000 }).then(() => true, () => false);
const results = [];
let ok = true;
const check = (name, pass, got) => { results.push(`${pass ? 'ok  ' : 'MISS'}  ${name}${got === undefined ? '' : `  (${typeof got === 'string' ? got : JSON.stringify(got)})`}`); if (!pass) ok = false; };

try {
  await page.goto(url);
  await page.waitForSelector('.pane canvas:not(.over)', { timeout: 15000 });
  await page.waitForFunction(() => !document.getElementById('status').textContent.startsWith('loading'), null, { timeout: 30000 });
  const gpuPath = await dom(() => !!jpDebug.view());
  const simple = await dom(() => document.body.classList.contains('simple'));
  const box = await page.locator('.pane canvas:not(.over)').boundingBox();

  await page.evaluate(() => { stubPad.connected = true; });
  await wait(150);
  const now = await dom(() => document.getElementById('pad-now').textContent);
  check('connect shows in the info panel', now.includes('Xbox'), now);


  // Left stick: half a second right at full tilt crosses about a third of the box.
  const x0 = (await st()).x, aim0 = (await st()).aim;
  await axes([1, 0, 0, 0]); await wait(500); await axes([0, 0, 0, 0]); await wait(50);
  check('pad mode on: the top bar steps aside for Start', await dom(() => document.body.classList.contains('pad') && getComputedStyle(document.getElementById('restart')).visibility === 'hidden'));
  let s = await st();
  const moved = (s.x - Math.max(x0, box.x)) / box.width;
  check('left stick moves the cursor, cursor shown', s.live && s.pointer.inside && moved > 0.15 && moved < 0.45, { moved: +moved.toFixed(3), live: s.live, inside: s.pointer.inside });
  await axes([0, -1, 0, 0]); await wait(3000); await axes([0, 0, 0, 0]); await wait(50);
  s = await st();
  check('the cursor stays in the box', s.y >= box.y && s.y < box.y + 2, { y: s.y, top: box.y });
  await axes([0, 1, 0, 0]); await wait(800); await axes([0, 0, 0, 0]); await wait(50);
  check('the left stick leaves the hose alone', (await st()).aim === aim0, { aim: (await st()).aim, was: aim0 });

  // Right stick: direction only; the pressure stays; letting go keeps the direction through the spring back.
  const level0 = (await st()).level;
  await axes([0, 0, 1, 0]); await wait(120); await axes([0, 0, 0, 0]); await wait(120);
  s = await st();
  check('right stick right: aim +90, pressure unchanged, kept on release', Math.abs(s.aim - Math.PI / 2) < 0.01 && s.level === level0, { aim: +s.aim.toFixed(3), level: s.level });
  await axes([0, 0, 0, 0.5]); await wait(250); await axes([0, 0, 0, 0]); await wait(120);
  s = await st();
  check('right stick half down: aim 0, pressure still unchanged', Math.abs(s.aim) < 0.01 && s.level === level0, { aim: +s.aim.toFixed(3), level: s.level });
  await axes([0, 0, -1, 0]); await wait(100); await axes([0, 0, -0.3, 0.2]); await wait(30); await axes([0, 0, 0, 0]); await wait(100);
  s = await st();
  check('the spring back keeps the direction', Math.abs(s.aim + Math.PI / 2) < 0.01, { aim: +s.aim.toFixed(3) });
  await axes([0, 0, 0.1, 0.1]); await wait(100);
  check('inside the dead zone nothing moves', Math.abs((await st()).aim + Math.PI / 2) < 0.01);
  await axes([0, 0, 0, 0]);
  check('the right stick leaves the cursor alone', (await st()).x === s.x);

  // D-pad: up and down the pressure a step, left and right the size, repeating while held.
  await tap(B.UP);
  let l1 = (await st()).level;
  check('d-pad up: pressure a step up', Math.abs(l1 - level0 - 1 / 23) < 1e-6, `${level0.toFixed(3)} to ${l1.toFixed(3)}`);
  await tap(B.DOWN); await tap(B.DOWN);
  l1 = (await st()).level;
  check('d-pad down twice: two steps down', Math.abs(l1 - level0 + 1 / 23) < 1e-6, `${level0.toFixed(3)} to ${l1.toFixed(3)}`);
  await button(B.UP, 1); await wait(3500); await button(B.UP, 0); await wait(50);
  check('d-pad up held: full pressure', (await st()).level === 1);
  const sizes = await dom(() => [...document.getElementById('brush').options].map((o) => o.value));
  const b0 = sizes.indexOf((await st()).brush);
  await tap(B.LEFT);
  let b1 = sizes.indexOf((await st()).brush);
  check('d-pad left one size down', b1 === b0 - 1, `${sizes[b0]} to ${sizes[b1]}`);
  await tap(B.RIGHT); await tap(B.RIGHT);
  b1 = sizes.indexOf((await st()).brush);
  check('d-pad right two taps two sizes up', b1 === b0 + 1, `${sizes[b0]} to ${sizes[b1]}`);
  await button(B.RIGHT, 1); await wait(700); await button(B.RIGHT, 0); await wait(50);
  const b2 = sizes.indexOf((await st()).brush);
  check('d-pad right held repeats', b2 >= Math.min(b1 + 3, sizes.length - 1) && b2 > b1, `${sizes[b1]} to ${sizes[b2]}`);
  await dom(() => { const s = document.getElementById('brush'); s.value = '16'; s.onchange(); });

  // Triggers: pour while RT is held, erase while LT is.
  await dom(() => [...document.querySelectorAll('#palette button')].find((b) => b.textContent === 'water').click());
  const particles = () => dom(() => Number((document.getElementById('label').textContent.match(/(\d+) particles/) ?? [])[1]));
  const p0 = await particles();
  await button(B.RT, 1); await wait(800);
  s = await st();
  await button(B.RT, 0); await wait(300);
  const p1 = await particles();
  check('RT held pours', s.pressing === 'pour' && s.pointer.down && !s.pointer.erase && p1 > p0, { pressing: s.pressing, down: s.pointer.down, particles: `${p0} to ${p1}` });
  check('RT let go stops', !(await st()).pointer.down);
  // The circle over the floor: the pour starts at its bottom, kept inside the world (pixel-game-4#68).
  await axes([0, 1, 0, 0]); await wait(2000); await axes([0, 0, 0, 0]); await wait(50);
  const p2 = await particles();
  await button(B.RT, 1); await wait(800);
  const p3 = await particles(); s = await st();
  await button(B.RT, 0); await wait(100);
  check('RT pours with the circle on the floor', p3 > p2, { y: s.pointer.y, brush: s.brush, particles: `${p2} to ${p3}` });
  await button(B.LT, 1); await wait(300);
  s = await st();
  check('LT held erases', s.pressing === 'erase' && s.pointer.down && s.pointer.erase);
  await button(B.LT, 0); await wait(100);
  check('LT let go stops', !(await st()).pointer.down);
  await button(B.RT, 0.2); await wait(100);
  check('a trigger under 0.3 does nothing', !(await st()).pointer.down);
  await button(B.RT, 0);

  // Back and A: the next tool, through all of them (simple mode omits heat and gun, adds fall).
  const guns = !simple && gpuPath && (await dom(() => !!globalThis.jpGuns));
  const cycle = simple ? ['draw', 'fall', 'erase', 'drop'] : ['draw', 'erase', 'heat', ...(guns ? ['gun'] : []), 'drop'];
  for (const want of cycle) { await tap(B.BACK); check(`Back: next tool (${want})`, (await st()).mode === want); }
  if (guns) {
    // The turret tool (#243, the cursor gun retired): Back to it, a turret put down and driven, RT held fires its
    // weapon at the row's rate from the turret's muzzle, the right stick lays it, RB and LB pick the weapon.
    for (let i = 0; i < 4; i++) await tap(B.BACK);
    const key = await dom(() => jpControl.turret(120, 400, 1, true));
    await wait(300);
    const mnt = () => dom(() => jpControl.mounts().find((m) => m.label === (jpControl.state().chosen)));
    const pick = async (name) => {
      for (let k = 0; k < 8 && (await mnt())?.weapons[(await mnt()).sel].row !== name; k++) { await tap(B.RB); await wait(50); }
      const m = await mnt();
      check(`gun: RB picks the ${name}`, m?.weapons[m.sel].row === name, { got: m?.weapons[m?.sel]?.row });
    };
    check('gun: a turret is put down and driven', key > 0 && (await st()).mode === 'gun' && (await dom(() => jpControl.state().chosen !== 'Cursor')), { key });
    const b0 = (await mnt())?.row?.bore;
    await axes([0, 0, 0, -1]); await wait(500); await axes([0, 0, 0, 0]); await wait(100);
    const b1 = (await mnt())?.row?.bore;
    check('gun: the right stick lays it', Number.isFinite(b0) && Number.isFinite(b1) && Math.abs(b1 - b0) > 2, { b0, b1 });
    await pick('rifle');
    const r0 = await dom(() => jpGuns.fired);
    await button(B.RT, 1); await wait(900);
    const r1 = await dom(() => jpGuns.fired);
    const held = (await mnt()).on;
    await button(B.RT, 0); await wait(300);
    const r2 = await dom(() => jpGuns.fired);
    await wait(300);
    const r3 = await dom(() => jpGuns.fired);
    check('gun: RT held fires more than once', held && r1 - r0 >= 2, { fired: `${r0} to ${r1}` });
    check('gun: RT let go stops firing', r3 === r2 && !(await mnt()).on, { after: `${r2} to ${r3}` });
    await tap(B.LB);
    check('gun: LB picks the one before', (await mnt()).weapons[(await mnt()).sel].row !== 'rifle');
    // The laser: RT held keeps the beam on every tick, let go turns it off.
    await pick('laser');
    const t0 = await dom(() => jpGuns.laser.stats.ticks);
    await button(B.RT, 1); await wait(600);
    const t1 = await dom(() => jpGuns.laser.stats.ticks), on = await dom(() => jpGuns.laser.on);
    await button(B.RT, 0); await wait(200);
    check('laser: RT held keeps the beam on', on && t1 - t0 >= 10, { ticks: `${t0} to ${t1}` });
    check('laser: RT let go turns it off', !(await dom(() => jpGuns.laser.on)));
    // The launcher: RT fires a grenade, which flies and then goes off (its fuze, 6 s at most).
    await pick('launcher');
    {
      const f0 = await dom(() => jpGuns.launched), bl = await dom(() => jpGuns.stats.blasts ?? 0);
      await button(B.RT, 1); await wait(200);
      const launched = (await dom(() => jpGuns.launched)) - f0;
      await button(B.RT, 0);
      check('launcher: RT fires a grenade', launched > 0, { launched });
      for (let k = 0; k < 60 && (await dom(() => jpGuns.stats.blasts ?? 0)) <= bl; k++) await wait(100);
      check('launcher: it goes off', (await dom(() => jpGuns.stats.blasts ?? 0)) > bl, { blasts: await dom(() => jpGuns.stats.blasts) });
    }
    // The RPG: RT fires one; it goes off where it strikes, or at the box's edge (#174).
    await pick('rpg');
    {
      const f0 = await dom(() => jpGuns.launched), bl = await dom(() => jpGuns.stats.blasts ?? 0);
      await button(B.RT, 1); await wait(200); await button(B.RT, 0);
      check('rpg: RT fires an RPG', (await dom(() => jpGuns.launched)) > f0);
      for (let k = 0; k < 80 && (await dom(() => jpGuns.stats.blasts ?? 0)) <= bl; k++) await wait(100);
      check('rpg: it goes off', (await dom(() => jpGuns.stats.blasts ?? 0)) > bl, { blasts: await dom(() => jpGuns.stats.blasts) });
    }
    // Y steps the hosts back round to the cursor.
    for (let k = 0; k < 6 && (await dom(() => jpControl.state())).chosen !== 'Cursor'; k++) { await tap(B.Y); await wait(50); }
    check('Y back to the cursor', (await dom(() => jpControl.state())).chosen === 'Cursor');
    await tap(B.BACK);
    check('Back from the gun: hose again', (await st()).mode === 'drop');
  }
  await tap(B.A);
  check('A: next tool too (draw)', (await st()).mode === 'draw');
  await dom(() => document.getElementById('m-drop').click());
  await tap(B.B);
  check('B: erase on', (await st()).mode === 'erase');
  await tap(B.B);
  check('B: erase off, back to the tool before', (await st()).mode === 'drop');
  await tap(B.X);
  check('X pauses', (await st()).paused === true);
  await tap(B.X);
  check('X resumes', (await st()).paused === false);

  // RB held: the wheel, two rings of the palette's tiles. A short push points into the inner ring, a full one the outer.
  const rings = await dom(() => {
    const all = [...document.querySelectorAll('#palette button')];
    const r = [all.filter((b) => b.dataset.slot < 10), all.filter((b) => b.dataset.slot >= 10)];
    return r.map((ring) => ring.map((b) => [b.textContent, b.disabled]));
  });
  const toward = (ring, len) => {
    const i = rings[ring].findIndex(([, d], j) => !d && j > 0);
    const a = (i / rings[ring].length) * Math.PI * 2;
    return { i, name: rings[ring][i][0], axes: [0, 0, Math.sin(a) * len, -Math.cos(a) * len] };
  };
  // The size and the pressure stay as they are when the material changes (pixel-game-4#74).
  await dom(() => { const b = document.getElementById('brush'); b.value = '24'; b.onchange(); });
  await tap(B.UP); await tap(B.UP);
  const before = await st();
  await button(B.RB, 1); await wait(100);
  s = await st();
  check('RB held opens the wheel, both rings filled', s.wheel.open && s.wheel.sizes[0] === rings[0].length && s.wheel.sizes[1] === rings[1].length, s.wheel.sizes);
  check('the wheel is ring arcs filled with tiles only', await dom(() => { const a = [...document.querySelectorAll('#wheel path')]; return a.length > 0 && a.every((p) => /^url\(#wheel-/.test(p.getAttribute('fill')) && document.querySelector(`${p.getAttribute('fill').slice(4, -1)} image`)); }));
  const inner = toward(0, 0.6);
  await axes(inner.axes); await wait(100);
  s = await st();
  check('a short push points into the inner ring', s.wheel.ring === 0 && s.wheel.slot === inner.i && s.wheel.name === inner.name, s.wheel);
  await button(B.RB, 0); await wait(100); await axes([0, 0, 0, 0]);
  s = await st();
  check('letting go of RB takes it', !s.wheel.open && s.material === inner.name, { want: inner.name, now: s.material, mode: s.mode });
  check('the new material keeps the size and pressure', s.brush === before.brush && s.level === before.level, { before: [before.brush, before.level], after: [s.brush, s.level] });
  await dom(() => document.getElementById('m-drop').click());
  if (rings[1].length) {
    const outer = toward(1, 1);
    await button(B.RB, 1); await wait(100); await axes(toward(1, 0.85).axes); await wait(100);
    s = await st();
    check('a push of 0.85 stays on the inner ring', s.wheel.ring === 0, s.wheel);
    await axes(outer.axes); await wait(100);
    s = await st();
    check('a full push reaches the outer ring', s.wheel.ring === 1 && s.wheel.slot === outer.i && s.wheel.name === outer.name, s.wheel);
    await button(B.RB, 0); await wait(100); await axes([0, 0, 0, 0]);
    s = await st();
    check('and letting go takes the outer slot', !s.wheel.open && s.material === outer.name, { want: outer.name, now: s.material, mode: s.mode });
    await dom(() => document.getElementById('m-drop').click());
  } else check('outer ring (none on this path)', true);
  await button(B.RB, 1); await wait(100); await tap(B.UP); await tap(B.RIGHT);
  s = await st();
  check('in the wheel the d-pad steps between slots', s.wheel.ring === (rings[1].length ? 1 : 0) && s.wheel.slot === 1, s.wheel);
  await axes([0.9, 0.9, 0, 0]); await wait(100);
  check('the left stick does not select', (await st()).wheel.slot === 1);
  await axes([0, 0, 0, 0]);
  await button(B.RB, 0); await wait(100);
  await dom(() => document.getElementById('m-drop').click());
  await dom(() => [...document.querySelectorAll('#palette button')].find((b) => b.textContent === 'water').click());
  const m0 = (await st()).material;
  await button(B.RB, 1); await wait(100); await button(B.RB, 0); await wait(100);
  check('RB tapped with the stick still closes, choosing nothing', !(await st()).wheel.open && (await st()).material === m0);

  // Start: the menu. Pause, settings and back, the scenario, restart asked first.
  const menu = async () => (await st()).menu;
  const goTo = async (label) => { const m = await menu(); const i = m.rows.findIndex(([l]) => l === label); for (let k = m.at; k !== i; k += Math.sign(i - k)) await tap(i > k ? B.DOWN : B.UP); };
  await tap(B.START);
  let mn = await menu();
  const wantMenu = simple ? 'continue,pause,restart,start again,settings' : 'continue,pause,restart,start again,scenario,settings';
  check('Start opens the menu', mn.open && mn.rows.map(([l]) => l).join(',') === wantMenu, mn.rows.map(([l]) => l));
  await tap(B.B);
  check('B closes it', !(await menu()).open);
  await tap(B.START); await goTo('pause'); await tap(B.A);
  s = await st();
  check('pause in the menu pauses and the menu stays', s.paused && s.menu.open && s.menu.rows[1][0] === 'resume');
  await tap(B.A);
  check('and resume resumes', !(await st()).paused);
  await goTo('settings'); await tap(B.A);
  mn = await menu();
  check('settings opens a submenu', mn.path.join('>') === 'menu>settings' && mn.rows.some(([l]) => l === 'info'), mn.rows);
  const quality = mn.rows.find(([l]) => l === 'quality');
  if (quality) {
    await tap(B.RIGHT);
    mn = await menu();
    check('d-pad right steps the quality', mn.rows[0][1] !== quality[1], `${quality[1]} to ${mn.rows[0][1]}`);
    await tap(B.A);
    check('picking a new quality asks first', await dom(() => !document.getElementById('ask').hidden));
    await tap(B.B);
    check('B in the dialog cancels', (await dom(() => document.getElementById('ask').hidden)) && (await dom(() => document.querySelector('#res .now').textContent)) === quality[1]);
  } else check('quality (hidden on this scene)', true);
  if (!(await menu()).open) await tap(B.START);
  await goTo('settings'); await tap(B.A); await tap(B.B);
  const settingsIdx = simple ? 4 : 5;
  check('B goes back a level', (await menu()).path.join('>') === 'menu' && (await menu()).at === settingsIdx, await menu());
  await goTo('settings'); await tap(B.A);
  const rows = (await menu()).rows.map(([l]) => l);
  if (simple) {
    const hiddenGone = ['smooth edges', 'hdr', 'temperature map', 'pressure map'].every((r) => !rows.includes(r));
    check('simple settings omits smooth, hdr, temp and pressure maps', hiddenGone, rows);
    if (rows.includes('backdrop')) {
      await goTo('backdrop');
      const seen = new Set();
      for (let k = 0; k < 4; k++) {
        seen.add((await menu()).rows.find(([l]) => l === 'backdrop')[1]);
        await tap(B.RIGHT);
      }
      check('simple backdrop cycles hall, mountain, forest only', [...seen].sort().join(',') === 'forest,hall,mountain', [...seen]);
    }
  } else {
    if ((await menu()).rows.some(([l]) => l === 'temperature map')) {
      await goTo('temperature map');
      const t0 = await dom(() => document.getElementById('map-temp').getAttribute('aria-pressed'));
      await tap(B.A);
      const t1 = await dom(() => document.getElementById('map-temp').getAttribute('aria-pressed'));
      check('the temperature map flips from settings', t0 !== t1, `${t0} to ${t1}`);
      await tap(B.A);
    } else check('temperature map (not on this path)', true);
    check(gpuPath ? 'smooth edges sits next to quality' : 'smooth edges left out on the CPU', gpuPath ? rows.indexOf('smooth edges') === rows.indexOf('quality') + 1 : !rows.includes('smooth edges'), rows);
    if (gpuPath) {
      await goTo('smooth edges');
      const m0 = await dom(() => document.getElementById('smooth').getAttribute('aria-pressed'));
      await tap(B.A);
      const m1 = await dom(() => document.getElementById('smooth').getAttribute('aria-pressed'));
      const v = (await menu()).rows.find(([l]) => l === 'smooth edges')[1];
      check('smooth edges flips from settings, the button agrees', m0 !== m1 && v === (m1 === 'true' ? 'on' : 'off'), `${m0} to ${m1}, menu ${v}`);
      await tap(B.A);
    }
  }
  await tap(B.B);

  // The scenario: in full mode d-pad steps it, A asks, A confirms and the run restarts on it.
  if (!simple) {
    await goTo('scenario');
    const sc0 = (await menu()).rows[4][1];
    await tap(B.RIGHT);
    const sc1 = (await menu()).rows[4][1];
    check('d-pad right steps the scenario', sc1 !== sc0, `${sc0} to ${sc1}`);
    await tap(B.A);
    check('picking it asks first', await dom(() => !document.getElementById('ask').hidden));
    await dom(() => { document.querySelector('.pane canvas:not(.over)').dataset.mark = '1'; });
    await tap(B.A);
    await page.waitForFunction(() => document.querySelector('.pane canvas:not(.over)')?.dataset.mark !== '1', null, { timeout: 15000 });
    const now2 = await dom(() => [document.getElementById('start').value, document.querySelector('#scn .now').textContent]);
    check('A confirms: restarted on it, the top bar agrees', now2[0] === sc1 && now2[1] === sc1, now2);
    await wait(1500);
  }

  // Restart from the menu, asked first.
  await dom(() => { document.querySelector('.pane canvas:not(.over)').dataset.mark = '1'; });
  if (!(await menu()).open) await tap(B.START);
  await goTo('restart'); await tap(B.A);
  check('restart asks', await soon(() => !document.getElementById('ask').hidden && !document.getElementById('menu')));
  await tap(B.B);
  check('B cancels, no restart', await dom(() => document.getElementById('ask').hidden && document.querySelector('.pane canvas:not(.over)')?.dataset.mark === '1'));
  await tap(B.START); await goTo('restart'); await tap(B.A); await tap(B.A);
  await page.waitForFunction(() => document.querySelector('.pane canvas:not(.over)')?.dataset.mark !== '1', null, { timeout: 15000 });
  check('A confirms, the run restarts', true);
  await wait(1000);
  await tap(B.START); await goTo('start again'); await tap(B.A);
  check('start again asks first', await dom(() => !document.getElementById('ask').hidden));
  await tap(B.B);
  await tap(B.START); await tap(B.START);
  check('Start closes the menu', !(await menu()).open);

  // The mouse restores the top bar; scenario picker is checked in full mode, backdrop dropdown in simple mode.
  await page.mouse.move(box.x + box.width * 0.3, box.y + box.height * 0.6);
  await wait(100);
  check('the mouse gives the top bar back', await dom(() => !document.body.classList.contains('pad') && getComputedStyle(document.getElementById('restart')).visibility === 'visible'));
  if (simple) {
    const backdrops = await dom(() => [...document.querySelectorAll('#bkd [role=option]')].map((b) => b.dataset.value));
    check('simple top bar has the backdrop dropdown', backdrops.length === 13 && backdrops.includes('forest'), backdrops);
  } else {
    const opts = await dom(() => [...document.querySelectorAll('#scn [role=option]')].map((o) => o.dataset.value));
    check('the top bar lists every scenario', opts.length > 3 && opts.includes('empty'), opts);
    await page.click('#scn .drop-btn');
    await page.click('#scn [role=option][data-value="empty"]');
    check('picking one asks first', await dom(() => !document.getElementById('ask').hidden));
    await page.click('#ask-yes');
    await page.waitForFunction(() => document.getElementById('start').value === 'empty' && document.querySelector('#scn .now').textContent === 'empty', null, { timeout: 15000 });
    check('confirmed: the start is empty', true);
    await wait(1500);
  }

  // The mouse still works beside the pad, and takes the cursor back.
  await page.mouse.move(box.x + box.width * 0.3, box.y + box.height * 0.6);
  await wait(100);
  s = await st();
  check('the mouse takes the cursor back', !s.live && Math.abs(s.x - (box.x + box.width * 0.3)) < 1, { live: s.live, x: s.x });
  await page.keyboard.press('KeyB'); await wait(50);
  check('keys still work', (await st()).mode === 'draw');
  await page.keyboard.press('KeyQ');

  await button(B.RT, 1); await wait(200);
  await page.evaluate(() => { stubPad.connected = false; });
  await wait(150);
  s = await st();
  const gone = await dom(() => document.getElementById('pad-now').textContent);
  check('disconnect lets go and says so', !s.pointer.down && !s.id && gone === 'none connected', { down: s.pointer.down, gone });
  await button(B.RT, 0);
  console.log(`url     ${url}\npath    ${gpuPath ? 'webgpu' : 'cpu'}`);
} catch (e) {
  results.push(`MISS  ${e.message.split('\n')[0]}`);
  ok = false;
}
for (const r of results) console.log(r);
for (const e of errors) console.log(`error   ${e}`);
await browser.close();
process.exit(ok && errors.length === 0 ? 0 : 1);
