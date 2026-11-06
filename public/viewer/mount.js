// A weapon mount (pixel-game-4#243, ADR 0104): what one host's gun station does with its commands. Each host (a tank,
// a placed turret) has one; its weapons are the host's loadout (data/mounts.toml through `GpuView::loadout`), and each
// keeps its own reload and magazine. A mount takes commands only, from whatever controls it (the player's controller
// in control.js, later a machine's): `aim(x, y)` lays the gun on a world pixel, `trigger(on)` presses or lets go,
// `select(i)` and `cycle(d)` change the weapon. It reads no keyboard, pad or pointer. `step(dt, row)` runs it one
// engine tick, with the host's row from `GpuView::vehicles` (its muzzle and bore); the shot is the engine's,
// `GpuView::vehicle_fire`, and the front end (guns.js) draws it.
//
// POTENTIAL: the trigger, reload and magazine could move to Rust (jp-play mounts.rs) so a machine controller or the
// case harness fires by the same law without a page.

// A press fires at once; held this many seconds it goes on firing at the row's rate (the old tool's, guns.js #110).
export const HOLD_S = 0.25;

export class Mount {
  constructor(view, id, weapons, front) {
    Object.assign(this, { view, id, front, sel: 0, t: 0, on: false, pending: false, heldFor: 0, target: null, beaming: false });
    this.weapons = weapons.map((w) => ({ ...w, left: w.magazine, ready: 0, shots: 0, launched: 0, last: null }));
  }

  weapon() { return this.weapons[this.sel]; }

  // Lays the gun on world pixel (x, y), held until changed; `aim(null)` lets the layer's rate move it.
  aim(x, y) {
    this.target = x == null ? null : [x, y];
    this.view.aim_at(this.id, x ?? NaN, y ?? NaN);
  }

  // Pressed (`on`) fires one when the weapon is ready, held fires at its rate; a press while paused fires nothing.
  trigger(on, paused = false) {
    if (on && !this.on) { this.pending = !paused; this.heldFor = 0; }
    if (!on) this.letGo();
    this.on = !!on;
  }

  select(i) {
    if (!(i >= 0 && i < this.weapons.length) || i === this.sel) return;
    this.letGo();
    this.sel = i;
    this.heldFor = 0;
    this.pending = false;
  }

  cycle(d = 1) { this.select((this.sel + d + this.weapons.length) % this.weapons.length); }

  letGo() { if (this.beaming) { this.front?.beamOff(); this.beaming = false; } }

  // Seconds until weapon `w` can fire again (its reload, or the gap between rounds).
  wait(w = this.weapon()) { return Math.max(0, w.ready - this.t); }

  // The trigger or a reload still running: the page keeps ticking the mounts while so.
  busy() { return this.on || this.pending || this.weapons.some((w) => w.ready > this.t); }

  // One engine tick of `dt` s. `row` is this host's entry of `GpuView::vehicles` this frame, or null.
  step(dt, row) {
    this.t += dt;
    for (const w of this.weapons) if (w.magazine > 0 && w.left === 0 && this.t >= w.ready) w.left = w.magazine;
    const w = this.weapon();
    if (!row) return;
    if (w.row === 'laser') {
      this.pending = false;
      if (this.on) { this.front?.beam(row.muzzle[0], row.muzzle[1], row.bore * Math.PI / 180); this.beaming = true; w.shots++; }
      return;
    }
    if (this.pending) { this.pending = false; this.shoot(w, row, false); return; }
    if (!this.on) return;
    this.heldFor += dt;
    if (this.heldFor >= HOLD_S) this.shoot(w, row, true);
  }

  // A shot of `w` if it is ready. Held, the next is due a period after the last was due, so the mean rate is the
  // row's between ticks; a slow frame never banks a burst.
  shoot(w, row, held) {
    if (this.t < w.ready - 1e-9 || (w.magazine > 0 && w.left === 0)) return false;
    const j = this.view.vehicle_fire(this.id, w.index);
    w.shots++;
    if (j > 0) w.launched++;
    w.last = { t: this.t, j, bore: row.bore, muzzle: row.muzzle };
    this.front?.shot(row.muzzle[0], row.muzzle[1], row.bore * Math.PI / 180, w.row, w.pellets, j > 0);
    const gap = 1 / (w.rate || 1);
    if (w.magazine > 0 && --w.left === 0) w.ready = this.t + w.reload_s;
    else w.ready = (held && w.ready > this.t - gap ? w.ready : this.t) + gap;
    return true;
  }

  // For the HUD and the checks.
  state() {
    return {
      id: this.id, sel: this.sel, on: this.on, t: this.t, target: this.target,
      weapons: this.weapons.map((w) => ({ name: w.name, row: w.row, shots: w.shots, launched: w.launched, left: w.left, magazine: w.magazine, wait: this.wait(w), last: w.last })),
    };
  }
}
