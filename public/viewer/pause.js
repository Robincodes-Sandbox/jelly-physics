// Center-screen pause sign and 3-in-a-row guard-pause restart prompt.
// Guard pauses count as "in a row" until the run restarts or runs continuously unpaused for HEALTHY_S seconds.

const HEALTHY_S = 5;

let enabled = false;
let phoneMode = false;
let plain = false;
let askFn = null;
let restartFn = null;

let box = null;
let titleEl = null;
let whyEl = null;
let hintEl = null;

let isPaused = false;
let reason = '';
let retrying = false;
let streak = 0;
let healthyS = 0;

export function init({ simpleOn, plainOn = false, phoneOn, ask, restart }) {
  enabled = simpleOn;
  plain = plainOn;
  phoneMode = phoneOn;
  askFn = ask;
  restartFn = restart;
  if (!enabled) return;

  const css = document.createElement('style');
  css.id = 'pause-css';
  css.textContent = `
#pause-sign {
  position: fixed;
  left: 50%; top: 50%;
  transform: translate(-50%, -50%);
  z-index: 18;
  pointer-events: none;
  background: #0d0f14eb;
  border: 2px solid var(--hot);
  box-shadow: 6px 6px 0 #000;
  padding: 14px 28px;
  text-align: center;
  max-width: min(440px, calc(100vw - 32px));
  box-sizing: border-box;
}
#pause-sign[hidden] { display: none; }
#pause-sign.guard { border-color: var(--erase); }
#pause-title {
  font-size: 28px;
  line-height: 1.15;
  font-weight: bold;
  letter-spacing: .16em;
  text-transform: uppercase;
  color: var(--hot);
}
#pause-sign.guard #pause-title { color: var(--erase); }
#pause-why {
  margin-top: 8px;
  font-size: 12px;
  line-height: 1.45;
  color: var(--ink);
}
#pause-why:empty { display: none; }
#pause-hint {
  margin-top: 6px;
  font-size: 11px;
  color: var(--dim);
}
body.simple.guard-paused #notice { display: none; }
`;
  document.head.append(css);

  box = document.createElement('div');
  box.id = 'pause-sign';
  box.hidden = true;
  box.setAttribute('role', 'status');
  box.setAttribute('aria-live', 'polite');

  titleEl = document.createElement('div');
  titleEl.id = 'pause-title';
  titleEl.textContent = 'PAUSED';

  whyEl = document.createElement('div');
  whyEl.id = 'pause-why';

  hintEl = document.createElement('div');
  hintEl.id = 'pause-hint';

  box.append(titleEl, whyEl, hintEl);
  document.body.append(box);
}

function render() {
  if (!enabled || !box) return;
  box.hidden = !isPaused;
  const isGuard = isPaused && !!reason;
  box.classList.toggle('guard', isGuard);
  document.body.classList.toggle('guard-paused', isGuard);
  if (!isPaused) return;
  whyEl.textContent = reason;
  hintEl.textContent = plain ? (retrying ? '' : isGuard ? 'Press Play to carry on, or Clear to start again.' : '') : isGuard
    ? (phoneMode ? 'tap play to try again, or restart' : 'press space to try again, or R to restart')
    : (phoneMode ? 'tap play to resume' : 'press space to resume');
}

export function setPaused(on) {
  isPaused = !!on;
  if (!isPaused) reason = '';
  render();
}

export function onGuard({ kind, gapMs, vmax, blame = '' }) {
  retrying = plain && kind === 'stalled' && streak < 2;
  reason = plain ? (retrying ? 'Catching up' : kind === 'stalled' ? 'This is running slowly here.' : 'Something moved too fast.') : kind === 'stalled'
    ? `simulation slowed down: frames took ${gapMs} ms${blame}`
    : `simulation hit an unstable speed (${vmax} m/s)${blame}`;
  streak += 1;
  healthyS = 0;
  isPaused = true;
  render();
  if (enabled && streak >= 3 && askFn && restartFn) {
    streak = 0;
    askFn(plain ? 'This keeps stopping here. Start again?' : 'It looks like the simulation is stuck. Do you want to restart?', plain ? 'Start again' : 'restart', () => restartFn());
  }
}

export function tick(dt, paused) {
  if (paused || streak === 0) return;
  healthyS += dt;
  if (healthyS >= HEALTHY_S) {
    streak = 0;
    healthyS = 0;
  }
}

export function reset() {
  streak = 0;
  healthyS = 0;
  reason = '';
  render();
}

export const state = () => ({ paused: isPaused, reason, streak, healthyS: +healthyS.toFixed(2) });
