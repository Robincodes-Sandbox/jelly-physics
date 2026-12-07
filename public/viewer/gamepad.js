// A game controller (pixel-game-4#64, layout v2 #65), read each frame through the Gamepad API's standard layout (an
// Xbox pad on Windows reports it). Mouse and keyboard keep working beside it; moving the mouse puts the pad's cursor
// where it is, and gives the top bar back (the pad hides it: Start's menu stands in for it).
//   left stick   moves the cursor over the box, CROSS_S to cross it at full tilt whatever the quality
//   right stick  the hose's direction (and the gun's); let go and it stays
//   d-pad        up and down the hose's pressure, left and right the brush size (in a menu or the wheel: chooses)
//   RT / LT      held: pour (or draw, or fire the gun) / erase, at the cursor
//   RB           held: the material wheel at the cursor; the right stick points (pushed further, the outer ring),
//                the d-pad steps, letting go chooses
//   A            next tool, as Back
//   B            erase on and off
//   X            pause
//   Back         next tool: hose, draw, erase, heat, gun
//   Start        the menu: continue, pause, restart, start again, scenario, settings
// In the house dialog A confirms and B cancels; in the menu the d-pad moves and steps a value, A picks, B goes back.
// Y steps what the input drives: the cursor, then each machine (control.js); driving one, the left stick drives it and
// the right stick lays its gun, RT held fires it (one shot, then the weapon's rate), RB and LB pick its weapon, d-pad
// up and down its power a tenth a press (repeating held, as the hose's pressure), left and right a stream's width, X and Start as above. The stick clicks do nothing. `poll(now, api)` runs it; `api` is the viewer's side (see viewer.js).

import * as control from './control.js';

const DEAD = 0.15;
const TRIGGER = 0.3;
// A held button or d-pad repeats after the first wait, then at the second, ms.
const REPEAT_MS = [380, 110];
// Seconds to cross the box's width at full tilt; the response is squared for fine moves near the centre.
const CROSS_S = 1.6;
// Letting go of the right stick springs it back through smaller pushes; the hose keeps the direction of the strongest
// push of the last SPRING_MS instead.
const SPRING_MS = 150;
// The d-pad's power step while a host is driven, as the keys' (control.js).
const POWER_STEP = 0.1;
export const BUTTON = { A: 0, B: 1, X: 2, Y: 3, LB: 4, RB: 5, LT: 6, RT: 7, BACK: 8, START: 9, UP: 12, DOWN: 13, LEFT: 14, RIGHT: 15 };

let id = '', was = [], next = {}, last = 0;
let x = 0, y = 0, live = false, pressing = null, wheel = false;
let aimed = [];

// What the pad is doing, for the help line and the checks.
export const state = () => ({ id, live, x, y, pressing, wheel });

// A stick past the dead zone, rescaled so its length runs 0 to 1 from the zone's edge.
function stick(ax, ay) {
  const m = Math.hypot(ax, ay);
  if (!(m > DEAD)) return { x: 0, y: 0, m: 0 };
  const k = Math.min(1, (m - DEAD) / (1 - DEAD)) / m;
  return { x: ax * k, y: ay * k, m: Math.min(1, (m - DEAD) / (1 - DEAD)) };
}

// The cursor follows the mouse, so the pad picks up where the mouse left off.
addEventListener('pointermove', (e) => { if (e.isTrusted) { x = e.clientX; y = e.clientY; live = false; padMode(false); } }, { passive: true });

// Pad mode: the body's `pad` class from the pad's first input until the mouse moves or a key goes down.
const padMode = (on) => document.body.classList.toggle('pad', on);
addEventListener('keydown', (e) => { if (e.isTrusted) padMode(false); }, { passive: true, capture: true });

export function poll(now, api) {
  const dt = Math.min(0.1, last ? (now - last) / 1000 : 0);
  last = now;
  const g = [...(navigator.getGamepads?.() ?? [])].find((p) => p && p.connected);
  if (!g) {
    if (id) { if (pressing) api.release(); pressing = null; if (wheel) api.wheel(false); wheel = false; id = ''; live = false; was = []; padMode(false); api.connected(''); }
    return;
  }
  if (g.id !== id) { id = g.id; was = g.buttons.map(() => true); api.connected(id); }
  const down = (i) => { const b = g.buttons[i]; return !!b && (i === BUTTON.LT || i === BUTTON.RT ? b.value > TRIGGER : b.pressed || b.value > 0.5); };
  const now_ = g.buttons.map((_, i) => down(i));
  const edge = (i) => now_[i] && !was[i];
  const repeat = (i) => {
    if (!now_[i]) { delete next[i]; return false; }
    if (!was[i]) { next[i] = now + REPEAT_MS[0]; return true; }
    if (now >= next[i]) { next[i] = now + REPEAT_MS[1]; return true; }
    return false;
  };
  const ls = stick(g.axes[0] ?? 0, g.axes[1] ?? 0), rs = stick(g.axes[2] ?? 0, g.axes[3] ?? 0);
  if (ls.m || rs.m || now_.some((b, i) => b && !was[i])) padMode(true);
  const modal = api.modal();
  if (modal === 'ask' || modal === 'modal') {
    if (edge(BUTTON.A)) api.answer(true);
    else if (edge(BUTTON.B)) api.answer(false);
  } else if (modal === 'menu') {
    if (repeat(BUTTON.UP)) api.menu('move', -1);
    if (repeat(BUTTON.DOWN)) api.menu('move', 1);
    if (repeat(BUTTON.LEFT)) api.menu('side', -1);
    if (repeat(BUTTON.RIGHT)) api.menu('side', 1);
    if (edge(BUTTON.A)) api.menu('pick');
    else if (edge(BUTTON.B)) api.menu('back');
    else if (edge(BUTTON.START)) api.menu('close');
  } else if (control.driving()) {
    if (pressing) { api.release(); pressing = null; }
    control.pad(ls, rs);
    const pulled = !!now_[BUTTON.RT];
    if (pulled !== control.state().pulls.includes('pad')) control.trigger('pad', pulled);
    if (edge(BUTTON.RB)) control.pick({ d: 1 });
    if (edge(BUTTON.LB)) control.pick({ d: -1 });
    if (repeat(BUTTON.UP)) control.power({ d: POWER_STEP });
    if (repeat(BUTTON.DOWN)) control.power({ d: -POWER_STEP });
    if (repeat(BUTTON.RIGHT)) control.width({ d: 1 });
    if (repeat(BUTTON.LEFT)) control.width({ d: -1 });
    if (edge(BUTTON.Y)) control.cycle();
    if (edge(BUTTON.X)) api.pause();
    if (edge(BUTTON.START)) api.menu('open');
  } else if (wheel) {
    if (rs.m) api.steer(rs.x, rs.y);
    if (repeat(BUTTON.LEFT)) api.nudge(-1, 0);
    if (repeat(BUTTON.RIGHT)) api.nudge(1, 0);
    if (repeat(BUTTON.UP)) api.nudge(0, 1);
    if (repeat(BUTTON.DOWN)) api.nudge(0, -1);
    if (!now_[BUTTON.RB]) { wheel = false; api.wheel(false); }
  } else {
    const box = api.box();
    if (box && !live && (x < box.left || x > box.right || y < box.top || y > box.bottom)) { x = box.left + box.width / 2; y = box.top + box.height / 2; }
    if (box && ls.m) {
      const v = (box.width / CROSS_S) * ls.m * dt;
      x = Math.min(box.right - 1, Math.max(box.left, x + ls.x * v));
      y = Math.min(box.bottom - 1, Math.max(box.top, y + ls.y * v));
      live = true;
      api.point(x, y);
    }
    // The hose's direction: followed while pushed; on letting go, that of the strongest push of the last SPRING_MS.
    if (rs.m) {
      aimed.push([now, rs.m, Math.atan2(rs.x, rs.y)]);
      aimed = aimed.filter(([t]) => now - t <= SPRING_MS);
      api.aim(Math.atan2(rs.x, rs.y));
    } else if (aimed.length) {
      api.aim(aimed.reduce((b, e) => (e[1] > b[1] ? e : b))[2]);
      aimed = [];
    }
    const want = now_[BUTTON.LT] ? 'erase' : now_[BUTTON.RT] ? 'pour' : null;
    if (want !== pressing) {
      if (pressing) api.release();
      if (want && box) { live = true; api.point(x, y); api.press(x, y, want === 'erase'); }
      pressing = want && box ? want : null;
    }
    if (repeat(BUTTON.UP)) api.pressure(1);
    if (repeat(BUTTON.DOWN)) api.pressure(-1);
    if (repeat(BUTTON.RIGHT)) api.size(1);
    if (repeat(BUTTON.LEFT)) api.size(-1);
    if (edge(BUTTON.RB)) {
      if (pressing) { api.release(); pressing = null; }
      wheel = api.wheel(true, live || !box ? x : box.left + box.width / 2, live || !box ? y : box.top + box.height / 2);
    }
    if (edge(BUTTON.A) || edge(BUTTON.BACK)) api.cycle();
    if (edge(BUTTON.Y)) control.cycle();
    if (edge(BUTTON.B)) api.erase();
    if (edge(BUTTON.X)) api.pause();
    if (edge(BUTTON.START)) { if (pressing) { api.release(); pressing = null; } api.menu('open'); }
    if (live) api.show(x, y);
  }
  was = now_;
}
