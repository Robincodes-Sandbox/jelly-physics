// A game controller (pixel-game-4#64), read each frame through the Gamepad API's standard layout (an Xbox pad on
// Windows reports it). Mouse and keyboard keep working beside it; moving the mouse puts the pad's cursor where it is.
//   left stick   the hose: where it points is the aim, how far is the pressure; let go and both stay
//   right stick  moves the cursor over the box, CROSS_S to cross it at full tilt whatever the quality
//   RT / LT      held: pour (or draw) / erase, at the cursor
//   RB / LB      brush size up / down
//   d-pad        left and right step through the materials, up and down a row of four
//   Y            held: the material wheel at the cursor; the right stick picks, A shows the next tool's ring,
//                letting go chooses
//   A            next tool: hose, draw (and heat when it is on)
//   B            erase on and off
//   X            pause
//   Start        the quality menu (d-pad up and down, A picks, B closes)
//   Back         restart, asked first
// In the house dialog A confirms and B cancels. `poll(now, api)` runs it; `api` is the viewer's side (see viewer.js).

const DEAD = 0.15;
const TRIGGER = 0.3;
// A held button or d-pad repeats after the first wait, then at the second, ms.
const REPEAT_MS = [380, 110];
// Seconds to cross the box's width at full tilt; the response is squared for fine moves near the centre.
const CROSS_S = 1.6;
// Letting go of the left stick springs it back through smaller pushes; the hose keeps the strongest of the last
// SPRING_MS instead.
const SPRING_MS = 150;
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
addEventListener('pointermove', (e) => { if (e.isTrusted) { x = e.clientX; y = e.clientY; live = false; } }, { passive: true });

export function poll(now, api) {
  const dt = Math.min(0.1, last ? (now - last) / 1000 : 0);
  last = now;
  const g = [...(navigator.getGamepads?.() ?? [])].find((p) => p && p.connected);
  if (!g) {
    if (id) { if (pressing) api.release(); pressing = null; if (wheel) api.wheel(false); wheel = false; id = ''; live = false; was = []; api.connected(''); }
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
  const modal = api.modal();
  if (modal === 'ask') {
    if (edge(BUTTON.A)) api.answer(true);
    else if (edge(BUTTON.B)) api.answer(false);
  } else if (modal === 'list') {
    if (repeat(BUTTON.UP)) api.list(-1);
    if (repeat(BUTTON.DOWN)) api.list(1);
    if (edge(BUTTON.A)) api.list(0);
    else if (edge(BUTTON.B) || edge(BUTTON.START)) api.list(null);
  } else if (wheel) {
    api.steer(rs.x, rs.y);
    if (edge(BUTTON.A)) api.wheelMode();
    if (!now_[BUTTON.Y]) { wheel = false; api.wheel(false); }
  } else {
    const box = api.box();
    if (box && !live && (x < box.left || x > box.right || y < box.top || y > box.bottom)) { x = box.left + box.width / 2; y = box.top + box.height / 2; }
    if (box && rs.m) {
      const v = (box.width / CROSS_S) * rs.m * dt;
      x = Math.min(box.right - 1, Math.max(box.left, x + rs.x * v));
      y = Math.min(box.bottom - 1, Math.max(box.top, y + rs.y * v));
      live = true;
      api.point(x, y);
    }
    // The hose: on while pushed, and on letting go the strongest push of the last SPRING_MS stays.
    if (ls.m) {
      aimed.push([now, ls.m, Math.atan2(ls.x, ls.y)]);
      aimed = aimed.filter(([t]) => now - t <= SPRING_MS);
      api.aim(Math.atan2(ls.x, ls.y), ls.m);
    } else if (aimed.length) {
      const [, m, a] = aimed.reduce((b, e) => (e[1] > b[1] ? e : b));
      api.aim(a, m);
      aimed = [];
    }
    const want = now_[BUTTON.LT] ? 'erase' : now_[BUTTON.RT] ? 'pour' : null;
    if (want !== pressing) {
      if (pressing) api.release();
      if (want && box) { live = true; api.point(x, y); api.press(x, y, want === 'erase'); }
      pressing = want && box ? want : null;
    }
    if (repeat(BUTTON.RB)) api.size(1);
    if (repeat(BUTTON.LB)) api.size(-1);
    if (repeat(BUTTON.RIGHT)) api.step(1);
    if (repeat(BUTTON.LEFT)) api.step(-1);
    if (repeat(BUTTON.DOWN)) api.step(4);
    if (repeat(BUTTON.UP)) api.step(-4);
    if (edge(BUTTON.Y)) {
      if (pressing) { api.release(); pressing = null; }
      wheel = api.wheel(true, live || !box ? x : box.left + box.width / 2, live || !box ? y : box.top + box.height / 2);
    }
    if (edge(BUTTON.A)) api.cycle();
    if (edge(BUTTON.B)) api.erase();
    if (edge(BUTTON.X)) api.pause();
    if (edge(BUTTON.START)) api.quality();
    if (edge(BUTTON.BACK)) api.restart();
    if (live) api.show(x, y);
  }
  was = now_;
}
