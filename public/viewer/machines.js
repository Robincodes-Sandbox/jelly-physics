// Machines in the viewer (pixel-game-4#272, ADR 0109): a machine of data/machines.toml put down by a start and driven
// from the control selector as a tank is. The keys become its intent (`GpuView::command`, jp-bodies `Intent`, the seam
// a CPU driver fills as well): left and right the throttle toward that side, up and down the arm's rate, Q and E the
// bucket's tilt, crowding it back and tipping it (pixel-game-4#301). The pointer lays the arm toward it, as it lays a
// gun. The panel shows its speed, the arm's and the bucket's angles, the boom's torque and its welds.
import { register, bodyOf } from './control.js';

const LINE = 'color:#9fd88f';

// The machine of `kind` with the middle of its wheels at world pixel x on the ground's top y, facing +x for a positive
// `facing`. Returns its entry in the selector, or null if there is no such kind or it did not fit.
export function place(view, x, y, facing, kind) {
  const id = view.machine(kind, x, y, facing);
  if (id < 0) return null;
  const n = globalThis.jpControl.keys().filter((t) => t.kind === 'machine' && t.label.startsWith(`${kind} `)).length + 1;
  return register({
    kind: 'machine', label: `${kind} ${n}`, view, id, facing,
    body: () => bodyOf(view, id),
    input({ drive, lay, tilt = 0 }) { view.command(id, drive * facing, lay, NaN); view.tilt(id, tilt, NaN); },
    remove() { view.remove_vehicle(id); },
    hud: () => panel(view, id),
  });
}

// One machine's state, from `GpuView::machines`, or null once it is gone.
export function state(view, id) {
  try { return JSON.parse(view.machines()).find((m) => m.id === id) ?? null; } catch { return null; }
}

function panel(view, id) {
  const m = state(view, id), b = bodyOf(view, id);
  if (!m || !b) return '';
  const arm = m.arm ? `  arm ${m.arm[1].toFixed(0)}&deg;` : '';
  const tilt = m.tilt ? `  bucket ${m.tilt[1].toFixed(0)}&deg;` : '';
  const boom = m.arm ? `  boom ${(m.arm_nm / 1000).toFixed(1)} kN m` : '';
  const welds = m.welds ? `  welds ${m.welds - m.broken}/${m.welds}` : '';
  return `<div style="${LINE}">${m.kind}  ${b.speed.toFixed(1)} m/s${arm}${tilt}${boom}${welds}</div>`;
}

// For the checks (tools/machine-check.mjs): the machines' state, and the kinds the data has.
globalThis.jpMachines = {
  list: () => { const v = globalThis.jpDebug?.view(); try { return v ? JSON.parse(v.machines()) : []; } catch { return []; } },
  kinds: () => { const v = globalThis.jpDebug?.view(); try { return v ? JSON.parse(v.machine_kinds()) : []; } catch { return []; } },
};
