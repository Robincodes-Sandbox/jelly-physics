// A weapon mount (pixel-game-4#243, ADR 0104): what one host's gun station does with its commands. Each host (a tank,
// a placed turret) has one; its weapons are the host's loadout (data/mounts.toml through `GpuView::loadout`), and each
// keeps its own reload and magazine. A mount takes commands only, from whatever controls it (the player's controller
// in control.js, later a machine's): `aim(x, y)` lays the gun on a world pixel, `trigger(on)` presses or lets go,
// `select(i)` and `cycle(d)` change the weapon, `setPower(p)` the charge (pixel-game-4#266). It reads no keyboard, pad
// or pointer. `step(dt, row)` runs it one engine tick, with the host's row from `GpuView::vehicles` (its muzzle and
// bore); the shot is the engine's, `GpuView::vehicle_fire`, and the front end (guns.js) draws it. A matter row
// (#265) is the engine's too: a stream held on with `vehicle_hold` while the trigger is, a blob a shot with
// `vehicle_blob`, of `palette()`'s material where the row takes the page's.
//
// POTENTIAL: the trigger, reload and magazine could move to Rust (jp-play mounts.rs) so a machine controller or the
// case harness fires by the same law without a page.

// A press fires at once; held this many seconds it goes on firing at the row's rate (the old tool's, guns.js #110).
export const HOLD_S = 0.25;
// The charge, a share of the muzzle speed: jp-play mounts.rs `POWER_MIN` to 1.
export const POWER_MIN = 0.1;
export const clampPower = (p) => (Number.isFinite(p) ? Math.min(1, Math.max(POWER_MIN, p)) : 1);

export class Mount {
  constructor(view, id, weapons, front, palette = () => 0) {
    Object.assign(this, { view, id, front, palette, sel: 0, t: 0, on: false, pending: false, heldFor: 0, target: null, beaming: false, streaming: false, power: 1 });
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

  // The charge for every weapon of the mount, POWER_MIN to 1; returns it.
  setPower(p) { this.power = clampPower(p); return this.power; }

  // The picked stream's width, px (pixel-game-4#191, sprayer.js), held by the engine to the row's range, 0 its own;
  // returns the width it runs at, or 0 for no stream.
  setWidth(px) {
    const w = this.weapon();
    return w?.kind === 'stream' ? this.view.vehicle_stream_width(this.id, w.slot, Math.max(0, Math.round(px) || 0)) : 0;
  }

  letGo() {
    if (this.beaming) { this.front?.beamOff(); this.beaming = false; }
    if (this.streaming) { this.view.vehicle_hold(this.id, this.weapon().slot, false, this.power, this.palette()); this.streaming = false; }
  }

  // The next shot's arc at the power set (`GpuView::aim_preview`): { hit, t s, end, points } in world pixels, the
  // world's pixel m and the muzzle speed m/s; or null (the beam, no muzzle).
  preview() {
    const w = this.weapon();
    if (!w || w.kind === 'laser') return null;
    const a = this.view.aim_preview(this.id, w.slot, this.power, this.palette());
    if (!a || a.length < 6) return null;
    const points = [];
    for (let i = 6; i + 1 < a.length; i += 2) points.push([a[i], a[i + 1]]);
    return { hit: a[0] > 0, t: a[1], end: [a[2], a[3]], pixelM: a[4], speed: a[5], points };
  }

  // Seconds until weapon `w` can fire again (its reload, or the gap between rounds).
  wait(w = this.weapon()) { return Math.max(0, w.ready - this.t); }

  // The trigger or a reload still running: the page keeps ticking the mounts while so.
  busy() { return this.on || this.pending || this.weapons.some((w) => w.ready > this.t); }

  // One engine tick of `dt` s. `row` is this host's entry of `GpuView::vehicles` this frame, or null.
  step(dt, row) {
    this.t += dt;
    for (const w of this.weapons) if (w.magazine > 0 && w.left === 0 && this.t >= w.ready) w.left = w.magazine;
    const w = this.weapon();
    if (!row || !w) return;
    if (w.row === 'laser') {
      this.pending = false;
      if (this.on) { this.front?.beam(row.muzzle[0], row.muzzle[1], row.bore * Math.PI / 180); this.beaming = true; w.shots++; }
      return;
    }
    if (w.kind === 'stream') {
      this.pending = false;
      if (this.on) {
        this.streaming = this.view.vehicle_hold(this.id, w.slot, true, this.power, this.palette());
        if (this.streaming) w.shots++;
      } else this.letGo();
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
    let j;
    if (w.kind === 'blob') {
      const e = this.view.vehicle_blob(this.id, w.slot, this.power, this.palette());
      j = e?.[0] ?? 0;
      w.last = { t: this.t, j, bore: row.bore, muzzle: row.muzzle, power: this.power, kg: e?.[1] ?? 0, p: [e?.[2] ?? 0, e?.[3] ?? 0], refused: e?.[4] ?? 0 };
    } else {
      j = this.view.vehicle_fire(this.id, w.index, this.power);
      w.last = { t: this.t, j, bore: row.bore, muzzle: row.muzzle, power: this.power };
      this.front?.shot(row.muzzle[0], row.muzzle[1], row.bore * Math.PI / 180, w.row, w.pellets, j > 0);
    }
    w.shots++;
    if (j > 0) w.launched++;
    const gap = 1 / (w.rate || 1);
    if (w.magazine > 0 && --w.left === 0) w.ready = this.t + w.reload_s;
    else w.ready = (held && w.ready > this.t - gap ? w.ready : this.t) + gap;
    return true;
  }

  // For the HUD and the checks.
  state() {
    return {
      id: this.id, sel: this.sel, on: this.on, t: this.t, target: this.target, power: this.power, streaming: this.streaming,
      weapons: this.weapons.map((w) => ({ name: w.name, row: w.row, kind: w.kind, shots: w.shots, launched: w.launched, left: w.left, magazine: w.magazine, wait: this.wait(w), last: w.last, speed_m_s: w.speed_m_s, blob_kg: w.blob_kg })),
    };
  }
}
