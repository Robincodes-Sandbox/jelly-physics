// The match (pixel-game-4#273, #274, ADR 0111): who controls each host (a tank, a turret, a machine such as the Loader,
// a figure), the player or the CPU, and how the game is
// played, in real time (the default) or in turns. The rules are the engine's (jp-play game.rs, cpu.rs through
// `GpuView::game_*`); this file seats the hosts, carries every controller's intent to the hosts' mounts and shows the
// match. The player's commands from control.js come through `player`: as the game's Player they pass as they came
// while the host may act and are held (no drive, no lay, the trigger let go) while it may not. The CPU's come from
// `game_tick` each engine tick in `step`, applied through the same mounts, so it fires by the same reloads and laws.
// With every tank the player's and real time nothing is seated and the hosts are the page's alone, as before.
//   panel   bottom right, with two hosts or more: real time or turns, each host the player's, the CPU's or out of the
//           match (any but a tank is out unless put in: it stands where it was, a neutral obstacle), the CPU's error
//           in metres at the target (0 lays its plan exactly); a change starts the match over
//   banner  top middle: the turn, whose it is and the seconds left, or the winner and a new match (a restart)
//   bars    over each seated tank its health, the share of the knockout's mass loss it has not lost
//   URL     ?play=turns, ?cpu=2 or cpu=1,2 (hosts by number: the tanks, then the rest as put down), ?player=3, ?off=1,
//           ?cpuerr=0.5 (m)
// In turns, when it is a tank of the player's turn, the control takes that tank.

const INTENT = 9;
const params = new URLSearchParams(location.search);
// The CPU's error, m, while the page has not set one: data/match.toml's.
const nums = (k) => (params.get(k) ?? '').split(',').map(Number).filter((n) => n > 0);
let cfg = {
  turns: params.get('play') === 'turns',
  cpu: new Set(nums('cpu')),
  player: new Set(nums('player')),
  off: new Set(nums('off')),
  err: Number.isFinite(parseFloat(params.get('cpuerr'))) ? Math.max(0, parseFloat(params.get('cpuerr'))) : null,
};
let host = null;
let panel = null;
let banner = null;
const bars = new Map();
let sig = '';
let view = null;
let state = null;
let turnSeen = -1;

// A host's id in the game: a vehicle's own, a figure's body's plus the engine's offset (jp-play `FIGURE_HOST`), since
// the two number from 0 apart.
const gid = (t) => (t.kind === 'figure' ? (view?.game_figure_host?.() ?? 0) + t.id : t.id);
// The hosts that can play, numbered from 1: the tanks, then the others.
const tanks = () => { const h = host?.hosts() ?? []; return [...h.filter((t) => t.kind === 'tank'), ...h.filter((t) => t.kind !== 'tank')]; };
const number = (t) => tanks().indexOf(t) + 1;
// Host number `n`'s seat: the CPU's, the player's, or out of the match ('off'); a tank is the player's, the rest out.
const role = (n, t) => (cfg.cpu.has(n) ? 'cpu' : cfg.player.has(n) ? 'player' : cfg.off.has(n) ? 'off' : t?.kind === 'tank' ? 'player' : 'off');
const isCpu = (t) => role(number(t), t) === 'cpu';
const playing = () => tanks().filter((t, i) => role(i + 1, t) !== 'off');
const seated = () => cfg.turns || playing().some(isCpu);
// A game is on: the page keeps ticking the mounts for it (control.js `busy`).
export const active = () => seated() && playing().length > 1 && !!view;

// The intent of host `t` as the engine reads it: throttle along the hull, lay, aim, trigger, weapon slot, power.
function floats(t, w) {
  const m = t.mount, a = w.aim ?? m.target;
  return [(w.drive ?? 0) * (t.facing ?? 1), w.lay ?? 0, a ? a[0] : NaN, a ? a[1] : NaN, w.trigger ? 1 : 0, m.weapon()?.slot ?? m.sel, m.power, 0, 0];
}

// The player's command for host `t` from control.js: some of { drive, lay } (each -1 to 1, drive toward the screen's
// side), { aim: [x, y] } world pixels, { trigger }. Applied as the game lets it.
export function player(t, cmd, paused = false) {
  t.want = { drive: 0, lay: 0, trigger: false, ...t.want, ...cmd };
  const f = t.view.player_input(gid(t), floats(t, t.want));
  const drive = f[0] * (t.facing ?? 1), lay = f[1], trigger = f[4] > 0.5;
  if ('drive' in cmd || 'lay' in cmd) t.input({ drive, lay });
  else if (t.applied && (t.applied.drive !== drive || t.applied.lay !== lay)) t.input({ drive, lay });
  t.applied = { drive, lay };
  if ('aim' in cmd && Number.isFinite(f[2])) t.mount.aim(f[2], f[3]);
  if ('trigger' in cmd || (t.mount.on && !trigger)) t.mount.trigger(trigger, paused);
}

// The intent `f` (INTENT numbers from `at`) applied to host `t`'s drive and mount, changing only what differs.
function apply(t, f, at) {
  const drive = f[at] * (t.facing ?? 1), lay = f[at + 1], m = t.mount;
  if (!t.applied || t.applied.drive !== drive || t.applied.lay !== lay) { t.input({ drive, lay }); t.applied = { drive, lay }; }
  if (Number.isFinite(f[at + 2]) && (!m.target || m.target[0] !== f[at + 2] || m.target[1] !== f[at + 3])) m.aim(f[at + 2], f[at + 3]);
  const slot = m.weapons.findIndex((w) => w.slot === f[at + 5]);
  if (slot >= 0 && slot !== m.sel) m.select(slot);
  if (m.power !== f[at + 6]) m.setPower(f[at + 6]);
  const trigger = f[at + 4] > 0.5;
  if (trigger !== m.on) m.trigger(trigger);
}

// Seats the hosts of `v` as `cfg` says, or none; the match starts over.
function seat(v) {
  view = v;
  if (!v?.game_seat) return;
  v.game_clear();
  if (seated()) {
    if (cfg.err != null) v.game_cpu_error(cfg.err);
    tanks().forEach((t, i) => { const r = role(i + 1, t); if (r !== 'off') v.game_seat(gid(t), r === 'cpu', i + 1); });
    v.game_mode(cfg.turns);
  }
  for (const t of host.hosts()) { t.want = null; t.applied = null; }
  turnSeen = -1;
}

// The hosts seated anew when the view or its tanks changed.
function sync() {
  const v = host?.view();
  const s = `${tanks().map((t) => `${t.kind}${t.id}`).join(',')}|${v ? 1 : 0}`;
  if (v !== view || s !== sig) { sig = s; seat(v); }
}

// One engine tick, before the mounts step: every seat's intent applied, the CPU's whole; the player's drive, lay and
// trigger as the game holds them (its weapon and charge are the page's).
export function step() {
  sync();
  if (!active()) return;
  const f = view.game_tick();
  const things = host.hosts();
  for (let i = 0; i + INTENT < f.length; i += INTENT + 1) {
    const t = things.find((h) => gid(h) === f[i]);
    if (!t) continue;
    if (isCpu(t)) { apply(t, f, i + 1); continue; }
    const drive = f[i + 1] * (t.facing ?? 1), lay = f[i + 2];
    if (t.applied && (t.applied.drive !== drive || t.applied.lay !== lay)) { t.input({ drive, lay }); t.applied = { drive, lay }; }
    if (f[i + 5] < 0.5 && t.mount.on) t.mount.trigger(false);
  }
}

// Puts the panel, the banner and the bars on the page. `hosts()` is control.js's hosts, `view()` the live view,
// `place(x, y)` world pixels to page pixels, `choose(key)` drives a host, `restart()` starts the start again.
export function mount({ hosts, view: liveView, place, choose, restart }) {
  host = { hosts, view: liveView, place, choose, restart };
  panel = document.createElement('div');
  panel.className = 'match';
  panel.style.cssText = 'position:fixed;right:12px;bottom:12px;z-index:6;font:11px/1.5 ui-monospace,monospace;color:#d8d8d8;background:rgba(14,16,22,.8);padding:5px 8px;display:none';
  document.body.append(panel);
  banner = document.createElement('div');
  banner.className = 'match-banner';
  banner.style.cssText = 'position:fixed;left:50%;top:52px;transform:translateX(-50%);z-index:6;font:12px/1.4 ui-monospace,monospace;color:#e8e8e8;background:rgba(14,16,22,.8);padding:4px 10px;display:none;white-space:nowrap';
  document.body.append(banner);
  const loop = () => { frame(); requestAnimationFrame(loop); };
  requestAnimationFrame(loop);
}

function build() {
  const ts = tanks();
  const roles = ts.map((t, i) => role(i + 1, t)).join(',');
  const key = `${ts.length}|${cfg.turns}|${roles}|${cfg.err}`;
  if (panel.dataset.key === key) return;
  panel.dataset.key = key;
  const err = cfg.err ?? state?.seats?.find((q) => q.cpu)?.cpu?.spread_m ?? 1;
  const opt = (v, n, on) => `<option value="${v}"${on ? ' selected' : ''}>${n}</option>`;
  panel.innerHTML = `<div>play <select data-k="mode">${opt('rt', 'real time', !cfg.turns)}${opt('turns', 'turns', cfg.turns)}</select></div>`
    + ts.map((t, i) => { const r = role(i + 1, t); return `<div>${t.label} <select data-k="tank" data-n="${i + 1}">${opt('player', 'player', r === 'player')}${opt('cpu', 'CPU', r === 'cpu')}${opt('off', 'out of it', r === 'off')}</select></div>`; }).join('')
    + `<div title="the CPU's error: how far off, m, its shot lands at the target's range; 0 lays its plan exactly">CPU error <input data-k="err" type="range" min="0" max="3" step="0.05" value="${err}" style="width:80px;vertical-align:middle"> <span class="v">${(+err).toFixed(2)} m</span></div>`;
  panel.querySelector('[data-k=mode]').onchange = (e) => { cfg.turns = e.target.value === 'turns'; seat(view); };
  for (const s of panel.querySelectorAll('[data-k=tank]')) {
    s.onchange = (e) => {
      const n = Number(e.target.dataset.n);
      for (const k of ['cpu', 'player', 'off']) cfg[k].delete(n);
      cfg[e.target.value].add(n);
      seat(view);
    };
  }
  const r = panel.querySelector('[data-k=err]');
  r.oninput = () => { cfg.err = Number(r.value); panel.querySelector('.v').textContent = `${cfg.err.toFixed(2)} m`; view?.game_cpu_error?.(cfg.err); panel.dataset.key = `${ts.length}|${cfg.turns}|${roles}|${cfg.err}`; };
  for (const el of panel.querySelectorAll('select, input')) el.addEventListener('keydown', (e) => e.stopPropagation());
}

// Each frame: the state read, the panel, the banner and the bars drawn, and the player's tank taken on its turn.
function frame() {
  if (!host) return;
  sync();
  const ts = tanks();
  panel.style.display = ts.length > 1 && view?.game_seat ? '' : 'none';
  if (ts.length > 1) build();
  state = active() ? JSON.parse(view.game_state()) : null;
  if (!state || state.seats.length === 0) { banner.style.display = 'none'; for (const b of bars.values()) b.remove(); bars.clear(); return; }
  const by = (id) => host.hosts().find((t) => gid(t) === id);
  const name = (id) => { const t = by(id); return t ? `${t.label}${isCpu(t) ? ' (CPU)' : ''}` : `host ${id}`; };
  let text;
  if (state.phase === 'over') {
    const w = state.seats.find((q) => q.team === state.winner);
    text = `${w ? name(w.host) : 'nobody'} wins <button class="again" style="font:inherit;margin-left:8px">new match</button>`;
  } else if (state.mode === 'turns') {
    const cur = state.current;
    text = `turn ${state.turn}: ${name(cur)} ${state.phase === 'aim' ? `aims, ${Math.ceil(state.left_s)} s` : 'shot away, settling'}`;
    const t = by(cur);
    if (state.turn !== turnSeen && state.phase === 'aim' && t && !isCpu(t)) host.choose(String(t.key));
    turnSeen = state.turn;
  } else text = 'real time';
  if (banner.dataset.text !== text) {
    banner.dataset.text = text;
    banner.innerHTML = text;
    const again = banner.querySelector('.again');
    if (again) again.onclick = () => host.restart();
  }
  banner.style.display = '';
  for (const q of state.seats) {
    let b = bars.get(q.host);
    if (!b) {
      b = document.createElement('div');
      b.style.cssText = 'position:fixed;width:36px;height:4px;background:rgba(0,0,0,.6);pointer-events:none;z-index:5;transform:translate(-50%,-100%)';
      b.innerHTML = '<i style="display:block;height:100%;background:#9fd88f"></i>';
      document.body.append(b);
      bars.set(q.host, b);
    }
    const p = q.at && host.place(q.at[0], q.at[1] + 24);
    b.style.display = p ? '' : 'none';
    if (p) { b.style.left = `${p[0]}px`; b.style.top = `${p[1]}px`; }
    const i = b.firstChild;
    i.style.width = `${Math.round(q.health * 100)}%`;
    i.style.background = q.out ? '#ff5c5c' : q.health < 0.4 ? '#ffb05c' : '#9fd88f';
  }
  for (const [id, b] of bars) if (!state.seats.some((q) => q.host === id)) { b.remove(); bars.delete(id); }
}

// For the checks (tools/cpu-loop-check.mjs): the game's state, and the panel's choices as a click would make them.
globalThis.jpMatch = {
  state: () => (view?.game_state ? JSON.parse(view.game_state()) : null),
  set({ turns, cpu, player, off, err } = {}) {
    if (turns != null) cfg.turns = !!turns;
    if (cpu) cfg.cpu = new Set(cpu);
    if (player) cfg.player = new Set(player);
    if (off) cfg.off = new Set(off);
    if (err != null) cfg.err = err;
    seat(view);
    return { turns: cfg.turns, roles: tanks().map((t, i) => [t.label, role(i + 1, t)]), err: cfg.err };
  },
};
