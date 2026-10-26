// Plans for the demo (pixel-game-4#9): an input timeline keyed by tick, run inside the page so a scenario repeats
// to the tick under `?fixed`. A plan is a list of steps `[tick, op, ...args]`, ticks counted from `play`:
//   ['key', k, down]           a key held or let go ('a', 'd', ' ')
//   ['aim', target, ...arg]    the mouse on a target (below); ['fire', on] holds the left button; ['gun', name]
//   ['place', target, ...arg]  the figure stood on a target, at rest
//   ['nade', target, fuse_s]   a grenade set at rest on a target with its fuse
//   ['block', material, dx0, dx1, h]  a solid from the ground up to h px over the figure's feet, dx0 to dx1 from it
//   ['region', name, target, r, film]  a recorder region r px around a target, its picture kept when `film`; ['mark', label]; ['snap', label]
//   ['shot', label]            pauses for the harness to take a picture; ['end']
// Targets: ['xy', x, y]; ['ground', dx] (the surface dx px from the figure, under its head); ['groundAt', x, below]; 'bunker' (its right
// face); 'pool' (just under the water's surface); 'wall' (the brick wall's left face); ['fig', dx, dy] (from its feet).
// The guard: a tick with vmax over `VMAX_STOP` or substeps at the cap ends the play as aborted, with the reason.

const VMAX_STOP = 50;
const HEAD = 26; // px over the figure's feet a 'ground' target looks down from: the figure is 22 tall

export function driver(api) {
  let plan = [], at = 0, from = 0, state = 'idle', why = '', done = null, pauseLabel = '', shotTick = 0;

  function target(t, ...arg) {
    const { level, fig } = api;
    // The surface under a height: scanning down from `from`, so a ledge overhead is not the ground.
    const surface = (x, from = api.H - 1) => { x = Math.round(x); let y = Math.min(api.H - 1, Math.round(from)); while (y > 0 && !api.solid(x, y - 1)) y--; while (y < api.H && api.solid(x, y)) y++; return y; };
    if (Array.isArray(t)) [t, ...arg] = t;
    switch (t) {
      case 'xy': return [arg[0], arg[1]];
      case 'fig': return [fig.x + (arg[0] ?? 0), fig.y + (arg[1] ?? 0)];
      case 'ground': return [fig.x + arg[0], surface(fig.x + arg[0], fig.y + HEAD)];
      case 'groundAt': return [arg[0], surface(arg[0], arg[1])];
      case 'bunker': { const [bx, by, bw, bh] = level.bunker; return [bx + bw + (arg[0] ?? 0), by + bh / 2]; }
      case 'pool': { const x = (level.pool[0] + level.pool[1]) / 2; return [x, level.top(Math.round(x)) + 4 + (arg[0] ?? 0)]; }
      case 'wall': { const x = level.wall[0]; return [x - 1 + (arg[0] ?? 0), level.top(x) + 10]; }
      default: throw new Error(`no target ${t}`);
    }
  }

  function apply([, op, ...a]) {
    const { rec } = api;
    switch (op) {
      case 'key': if (a[1]) api.keys.add(a[0]); else api.keys.delete(a[0]); break;
      case 'aim': { const [x, y] = target(...a); Object.assign(api.mouse, { x, y }); break; }
      case 'fire': api.mouse.left = !!a[0]; break;
      case 'gun': api.choose(api.guns.findIndex((g) => g.name === a[0])); break;
      case 'place': { const [x, y] = target(...a); Object.assign(api.fig, { x, y, vx: 0, vy: 0 }); break; }
      case 'nade': { const [x, y] = target(...a.slice(0, -1)); api.nade(x, y, a.at(-1)); break; }
      case 'block': {
        // Absolute to the figure's feet: the page reads occupancy once a frame, so blocks laid in one tick cannot
        // stack on each other's surfaces.
        const [m, dx0, dx1, h] = a, x0 = Math.round(api.fig.x + dx0), x1 = Math.round(api.fig.x + dx1), feet = Math.round(api.fig.y);
        let low = feet;
        for (let x = x0; x < x1; x++) low = Math.min(low, target('groundAt', x, feet + h + HEAD)[1]);
        api.paint(m, x0, low - 4, x1, feet + h);
        break;
      }
      case 'region': { const [name, t, r, film] = a, [x, y] = target(...[t].flat()); rec.region(name, [x - r, y - r, x + r, y + r], film); break; }
      case 'mark': rec.mark(a[0]); break;
      case 'snap': rec.snap(a[0]); break;
      case 'shot': state = 'shot'; pauseLabel = a[0]; shotTick = api.tick() - from; break;
      case 'end': finish('done'); break;
      default: throw new Error(`no op ${op}`);
    }
  }

  function finish(s, reason = '') {
    state = s; why = reason;
    api.mouse.left = false; api.keys.clear();
    api.rec.stop();
    done?.(api.rec.dump());
  }

  // Before a tick's work: the steps due at this tick.
  function tick() {
    if (state !== 'run') return;
    const t = api.tick() - from;
    while (at < plan.length && plan[at][0] <= t && state === 'run') apply(plan[at++]);
  }

  // After a tick's work: the guard.
  function guard() {
    if (state !== 'run' && state !== 'shot') return;
    const v = api.view.vmax(), s = api.view.substeps(), cap = api.view.substep_cap();
    if (!(v <= VMAX_STOP)) finish('aborted', `vmax ${v.toFixed(1)} m/s over ${VMAX_STOP} at tick ${api.tick() - from}`);
    else if (s >= cap) finish('aborted', `substeps at the cap (${s}) at tick ${api.tick() - from}`);
  }

  function play(p, opts = {}) {
    plan = [...p].sort((a, b) => a[0] - b[0]); at = 0; from = api.tick(); state = 'run'; why = '';
    api.rec.start({ ...opts, meta: { ...opts.meta, from } });
    return new Promise((resolve) => { done = resolve; });
  }

  return {
    play, tick, guard, target,
    resume() { if (state === 'shot') state = 'run'; },
    get state() { return state; }, get shotTick() { return shotTick; }, get why() { return why; }, get label() { return pauseLabel; },
    get paused() { return state !== 'run'; },
  };
}
